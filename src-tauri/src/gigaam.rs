//! Local GigaAM v3 CTC speech worker for the Balanced profile (Russian).
//!
//! The model is a PyTorch checkpoint driven by the user-provided Python
//! environment and `tools/gigaam/worker.py`. The worker is one persistent
//! process: the first request loads the model (several seconds), later
//! requests transcribe in a fraction of a second. Audio travels through the
//! stdin pipe as raw PCM16 and never touches the disk.
//!
//! Discovery mirrors the Vosk runtime: debug builds use `work/cache`, release
//! builds look next to the executable. `SCRIBA_GIGAAM_MODEL`,
//! `SCRIBA_GIGAAM_PYTHON` and `SCRIBA_GIGAAM_WORKER` override the paths.

use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{mpsc, Mutex},
    time::Duration,
};

const MODEL_FILE: &str = "v3_ctc.ckpt";
const NO_WINDOW: u32 = 0x0800_0000;
/// Long transcribe requests (up to the 30-minute capture limit) still finish
/// well inside this bound on CPU.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(240);

static WORKER: Mutex<Option<Worker>> = Mutex::new(None);

struct Worker {
    model: PathBuf,
    child: Child,
    input: ChildStdin,
    responses: mpsc::Receiver<Vec<u8>>,
}

/// True when the folder is a GigaAM v3 CTC model rather than a Vosk model.
pub fn is_model(path: &Path) -> bool {
    path.join(MODEL_FILE).is_file()
}

/// Application data folder (`%LOCALAPPDATA%\io.github.dimonquest.scribademon`),
/// where the downloadable Balanced add-on is unpacked (`gigaam/`, `tools/`).
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|root| PathBuf::from(root).join("io.github.dimonquest.scribademon"))
}

pub fn model() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("SCRIBA_GIGAAM_MODEL") {
        let path = PathBuf::from(value);
        return is_model(&path).then_some(path);
    }
    #[cfg(debug_assertions)]
    {
        let root = crate::microphone::cache();
        let path = root.join("giga");
        if is_model(&path) {
            return Some(path);
        }
    }
    if let Some(exe) = std::env::current_exe().ok() {
        if let Some(parent) = exe.parent() {
            let path = parent.join("gigaam");
            if is_model(&path) {
                return Some(path);
            }
        }
    }
    let path = data_dir()?.join("gigaam");
    is_model(&path).then_some(path)
}

pub fn python() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("SCRIBA_GIGAAM_PYTHON") {
        let path = PathBuf::from(value);
        return path.is_file().then_some(path);
    }
    #[cfg(debug_assertions)]
    {
        let path = crate::microphone::cache().join("giga/env/Scripts/python.exe");
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(exe) = std::env::current_exe().ok() {
        if let Some(parent) = exe.parent() {
            let path = parent.join("gigaam/env/Scripts/python.exe");
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let path = data_dir()?.join("gigaam/env/Scripts/python.exe");
    path.is_file().then_some(path)
}

pub fn worker_script() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("SCRIBA_GIGAAM_WORKER") {
        let path = PathBuf::from(value);
        return path.is_file().then_some(path);
    }
    #[cfg(debug_assertions)]
    {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"));
        for dir in source.ancestors().skip(1).take(3) {
            let path = dir.join("tools/gigaam/worker.py");
            if path.is_file() {
                return Some(path);
            }
        }
    }
    if let Some(exe) = std::env::current_exe().ok() {
        if let Some(parent) = exe.parent() {
            let path = parent.join("tools/gigaam/worker.py");
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let path = data_dir()?.join("tools/gigaam/worker.py");
    path.is_file().then_some(path)
}

/// The model folder when the Balanced profile can actually run here.
pub fn available() -> Option<String> {
    let model = model()?;
    python()?;
    worker_script()?;
    Some(model.display().to_string())
}

/// Validates a selected model folder before a capture starts.
pub fn check(path: &Path) -> Result<(), &'static str> {
    if !is_model(path) {
        return Err("model");
    }
    if python().is_none() || worker_script().is_none() {
        return Err("engine");
    }
    Ok(())
}

fn stop(slot: &mut Option<Worker>) {
    if let Some(mut worker) = slot.take() {
        let _ = worker.child.kill();
        let _ = worker.child.wait();
    }
}

fn ensure(model: &Path) -> Result<(), &'static str> {
    // The frontend may pass the same folder with forward slashes; compare and
    // spawn with one canonical spelling so the warm worker is reused.
    let model = model.canonicalize().map_err(|_| "model")?;
    let mut guard = WORKER.lock().map_err(|_| "engine")?;
    let alive = guard
        .as_mut()
        .is_some_and(|worker| worker.model == model && worker.child.try_wait().ok().flatten().is_none());
    if alive {
        return Ok(());
    }
    stop(&mut guard);
    let python = python().ok_or("engine")?;
    let script = worker_script().ok_or("engine")?;
    let mut child = Command::new(&python)
        .arg(&script)
        .arg(&model)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|_| "engine")?;
    let input = child.stdin.take().ok_or("engine")?;
    let mut output = child.stdout.take().ok_or("engine")?;
    let (sender, responses) = mpsc::channel();
    std::thread::spawn(move || loop {
        let mut head = [0u8; 4];
        if output.read_exact(&mut head).is_err() {
            break;
        }
        let size = u32::from_le_bytes(head) as usize;
        if size > 16 * 1024 * 1024 {
            break;
        }
        let mut payload = vec![0u8; size];
        if output.read_exact(&mut payload).is_err() {
            break;
        }
        if sender.send(payload).is_err() {
            break;
        }
    });
    *guard = Some(Worker {
        model,
        child,
        input,
        responses,
    });
    Ok(())
}

fn request(samples: &[i16]) -> Result<String, &'static str> {
    let mut guard = WORKER.lock().map_err(|_| "engine")?;
    let Some(worker) = guard.as_mut() else {
        return Err("engine");
    };
    let mut message = Vec::with_capacity(4 + samples.len() * 2);
    message.extend_from_slice(&((samples.len() * 2) as u32).to_le_bytes());
    for sample in samples {
        message.extend_from_slice(&sample.to_le_bytes());
    }
    if worker.input.write_all(&message).is_err() || worker.input.flush().is_err() {
        stop(&mut guard);
        return Err("engine");
    }
    let payload = match worker.responses.recv_timeout(RESPONSE_TIMEOUT) {
        Ok(payload) => payload,
        Err(_) => {
            stop(&mut guard);
            return Err("recognition");
        }
    };
    let value: serde_json::Value = serde_json::from_slice(&payload).map_err(|_| "recognition")?;
    if value.get("error").is_some() {
        // A broken model or Python environment does not heal by itself; the
        // next dictation starts a fresh worker process.
        stop(&mut guard);
        return Err("recognition");
    }
    Ok(value
        .get("text")
        .and_then(|text| text.as_str())
        .unwrap_or_default()
        .to_owned())
}

/// Transcribes 16 kHz mono PCM16 samples with the given GigaAM model folder.
pub fn transcribe(model: &Path, samples: &[i16]) -> Result<String, &'static str> {
    ensure(model)?;
    request(samples)
}

/// Spawns the worker and loads the model ahead of the first dictation.
pub fn prewarm() {
    std::thread::spawn(|| {
        let Some(model) = model() else {
            return;
        };
        if ensure(&model).is_ok() {
            let _ = request(&[]);
        }
    });
}

#[tauri::command]
pub fn gigaam_model() -> Option<String> {
    available()
}

/// Non-blocking warm-up; the model loads in a background thread.
#[tauri::command]
pub fn gigaam_prewarm() {
    prewarm();
}

#[cfg(test)]
mod tests {
    use super::is_model;
    use std::path::Path;

    #[test]
    fn a_gigaam_folder_is_recognized_by_its_checkpoint() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_model(dir.path()));
        std::fs::write(dir.path().join("v3_ctc.ckpt"), b"x").unwrap();
        assert!(is_model(dir.path()));
        assert!(!is_model(Path::new("C:\\definitely\\missing")));
    }

    /// Requires the local GigaAM cache and Python environment:
    /// `cargo test --bin scribademon gigaam -- --ignored`.
    #[test]
    #[ignore]
    fn local_worker_transcribes_a_synthetic_phrase() {
        let model = super::model().expect("GigaAM model in work/cache/giga");
        let bytes = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../work/benchmark/work/synthetic/ru.wav"),
        )
        .expect("synthetic ru.wav");
        let start = bytes
            .windows(4)
            .position(|window| window == b"data")
            .expect("data chunk")
            + 8;
        let samples: Vec<i16> = bytes[start..]
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let text = super::transcribe(&model, &samples).expect("transcription");
        assert!(text.contains("пятницы"), "{text}");
        assert!(text.contains("сорок два"), "{text}");
    }
}
