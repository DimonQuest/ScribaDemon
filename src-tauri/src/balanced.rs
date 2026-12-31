//! Downloadable Balanced (GigaAM) add-on.
//!
//! The Balanced profile needs a self-contained Python environment with PyTorch,
//! the GigaAM v3 CTC checkpoint and the worker script (~670 MB compressed).
//! The installer stays small: the add-on is a release asset that is downloaded
//! on demand into the application data folder as `gigaam/` and
//! `tools/gigaam/worker.py`; `gigaam` discovers it there.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    sync::Mutex,
    time::{Duration, Instant},
};

const ARCHIVE: &str = "ScribaDemon-balanced-addon-x64.zip";
const URL: &str =
    "https://github.com/DimonQuest/ScribaDemon/releases/download/balanced-v1/ScribaDemon-balanced-addon-x64.zip";
const SIZE: u64 = 700_567_585;
const SHA256: &str = "60F2DD959BBF2A704D8C309764677B829F76F055F3A70282EB234E8499D7314E";
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Clone)]
pub struct AddonStatus {
    pub active: bool,
    pub bytes: u64,
    pub total: u64,
    pub speed: f64,
    pub verifying: bool,
    pub error: Option<&'static str>,
}

fn idle(error: Option<&'static str>) -> AddonStatus {
    AddonStatus {
        active: false,
        bytes: 0,
        total: SIZE,
        speed: 0.0,
        verifying: false,
        error,
    }
}

static JOB: Mutex<Option<AddonStatus>> = Mutex::new(None);
static CANCEL: AtomicBool = AtomicBool::new(false);

fn update(change: impl FnOnce(&mut AddonStatus)) {
    if let Ok(mut job) = JOB.lock() {
        let status = job.get_or_insert_with(|| idle(None));
        change(status);
    }
}

#[tauri::command]
pub fn balanced_addon_status() -> AddonStatus {
    JOB.lock()
        .ok()
        .and_then(|job| job.clone())
        .unwrap_or_else(|| idle(None))
}

#[tauri::command]
pub fn balanced_addon_cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// Starts the download and installation in the background; progress is read
/// with [`balanced_addon_status`]. `busy` while another installation runs.
#[tauri::command]
pub fn balanced_addon_start() -> Result<(), &'static str> {
    {
        let mut job = JOB.lock().map_err(|_| "busy")?;
        if job.as_ref().is_some_and(|status| status.active) {
            return Err("busy");
        }
        *job = Some(AddonStatus {
            active: true,
            bytes: 0,
            total: SIZE,
            speed: 0.0,
            verifying: false,
            error: None,
        });
    }
    CANCEL.store(false, Ordering::Relaxed);
    std::thread::spawn(|| {
        let failure = install().err();
        if let Ok(mut job) = JOB.lock() {
            *job = Some(idle(failure));
        }
    });
    Ok(())
}

fn system(tool: &str) -> Result<Command, &'static str> {
    let mut command = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("runtime")?)
            .join("System32")
            .join(tool),
    );
    command.creation_flags(NO_WINDOW);
    Ok(command)
}

fn install() -> Result<(), &'static str> {
    let dir = crate::gigaam::data_dir().ok_or("runtime")?;
    fs::create_dir_all(&dir).map_err(|_| "disk")?;
    let part = dir.join("balanced-addon.zip.part");
    let start = Instant::now();
    let initial = part.metadata().map(|meta| meta.len()).unwrap_or(0);
    if initial < SIZE {
        let mut child = system("curl.exe")?
            .args([
                "-q",
                "-L",
                "--fail",
                "--proto",
                "=https",
                "--connect-timeout",
                "15",
                "--speed-limit",
                "1024",
                "--speed-time",
                "60",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(&part)
            .arg(URL)
            .spawn()
            .map_err(|_| "runtime")?;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            if CANCEL.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(&part);
                return Ok(());
            }
            let bytes = part.metadata().map(|meta| meta.len()).unwrap_or(0);
            let speed = bytes.saturating_sub(initial) as f64 / start.elapsed().as_secs_f64().max(0.001);
            update(|status| {
                status.bytes = bytes;
                status.speed = speed;
            });
            if let Some(status) = child.try_wait().map_err(|_| "runtime")? {
                if !status.success() {
                    return Err(if status.code() == Some(23) {
                        "disk"
                    } else {
                        "network"
                    });
                }
                break;
            }
        }
    }
    update(|status| {
        status.bytes = SIZE;
        status.verifying = true;
    });
    let mut file = fs::File::open(&part).map_err(|_| "disk")?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut length = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(|_| "disk")?;
        if read == 0 {
            break;
        }
        length += read as u64;
        hash.update(&buffer[..read]);
    }
    let digest = hash.finalize().iter().map(|byte| format!("{byte:02X}")).collect::<String>();
    if length != SIZE || digest != SHA256 {
        drop(file);
        let _ = fs::remove_file(&part);
        return Err("checksum");
    }
    // Only the add-on layout is accepted: no absolute paths, drive letters or
    // parent components inside the archive.
    let list = system("tar.exe")?
        .arg("-tf")
        .arg(&part)
        .stdout(Stdio::piped())
        .output()
        .map_err(|_| "runtime")?;
    let valid = list.status.success()
        && String::from_utf8_lossy(&list.stdout).lines().all(|line| {
            (line.starts_with("gigaam/") || line.starts_with("tools/"))
                && !line.contains([':', '\\'])
                && !line.split('/').any(|part| part == "..")
        });
    if !valid {
        return Err("archive");
    }
    let status = system("tar.exe")?
        .arg("-xf")
        .arg(&part)
        .arg("-C")
        .arg(&dir)
        .status()
        .map_err(|_| "runtime")?;
    if !status.success() {
        return Err("archive");
    }
    drop(file);
    let _ = fs::remove_file(&part);
    Ok(())
}

/// File name of the add-on archive; keeps the constant referenced in tests.
pub fn archive_name() -> &'static str {
    ARCHIVE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_addon_status_is_idle_by_default() {
        let status = balanced_addon_status();
        assert!(!status.active);
        assert_eq!(status.total, SIZE);
        assert!(status.error.is_none());
    }

    #[test]
    fn the_archive_has_a_pinned_size_and_checksum() {
        assert!(SIZE > 500_000_000);
        assert_eq!(SHA256.len(), 64);
        assert!(archive_name().ends_with(".zip"));
    }
}
