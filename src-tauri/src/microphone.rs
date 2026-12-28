use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use scribademon::{audio::Input, SpeechEngine, SpeechError, Vosk};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, AtomicU8, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::State;

type Outcome<T> = Result<T, &'static str>;

enum Finish {
    Stop,
    Cancel,
    Failed(&'static str),
}

struct Session {
    anchor: Option<crate::delivery::Anchor>,
    id: u32,
    level: Arc<AtomicU8>,
    end: mpsc::Sender<Finish>,
    worker: thread::JoinHandle<Outcome<Option<String>>>,
    preview: Arc<Mutex<String>>,
    dictation: bool,
}

#[derive(Default)]
pub struct Recorder(Mutex<Option<Session>>);

impl Recorder {
    pub fn status(&self) -> Option<&'static str> {
        let session = self.0.lock().ok()?;
        Some(match session.as_ref() {
            None => "off",
            Some(s) if s.worker.is_finished() => "off",
            Some(s) if !s.dictation => "testing",
            Some(_) => "recording",
        })
    }

    pub fn cancel_all(&self) {
        if let Ok(mut guard) = self.0.lock() {
            if let Some(session) = guard.take() {
                let _ = session.end.send(Finish::Cancel);
            }
        }
    }

    fn take(&self, id: u32) -> Outcome<Session> {
        let mut guard = self.0.lock().map_err(|_| "device")?;
        if guard.as_ref().map(|s| s.id) != Some(id) {
            return Err("expired");
        }
        guard.take().ok_or("expired")
    }
}

#[cfg(debug_assertions)]
fn cache() -> PathBuf {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    source
        .ancestors()
        .skip(1)
        .take(3)
        .filter(|dir| dir.join(".git").exists() && dir.join("src-tauri/Cargo.toml").is_file())
        .map(|dir| dir.join("work/cache"))
        .find(|dir| {
            dir.join("venv/Lib/site-packages/vosk/libvosk.dll")
                .is_file()
        })
        .unwrap_or_default()
}

fn runtime() -> Outcome<PathBuf> {
    #[cfg(debug_assertions)]
    {
        let dev = cache();
        if dev.is_absolute() {
            return Ok(dev.join("venv/Lib/site-packages/vosk"));
        }
    }
    let exe = std::env::current_exe().map_err(|_| "runtime")?;
    Ok(exe.parent().ok_or("runtime")?.join("vosk"))
}

#[tauri::command]
pub fn local_speech_models(store: State<'_, scribademon::models::Store>) -> Vec<String> {
    let registered = store.installed().unwrap_or_default();
    if !registered.is_empty() {
        return registered.into_iter().map(|r| r.path).collect();
    }
    #[cfg(debug_assertions)]
    {
        let root = cache();
        if root.is_absolute() {
            return ["vosk-model-small-ru-0.22", "vosk-model-small-en-us-0.15"]
                .iter()
                .map(|name| root.join(name))
                .filter(|dir| dir.is_dir())
                .map(|dir| dir.display().to_string())
                .collect();
        }
    }
    Vec::new()
}

#[tauri::command]
pub fn microphones() -> Outcome<Vec<String>> {
    Ok(cpal::default_host()
        .input_devices()
        .map_err(|_| "device")?
        .filter_map(|device| device.name().ok())
        .collect())
}

fn selected(name: Option<String>) -> Outcome<cpal::Device> {
    let host = cpal::default_host();
    if let Some(name) = name {
        let mut matching = host
            .input_devices()
            .map_err(|_| "device")?
            .filter(|device| device.name().ok().as_ref() == Some(&name));
        let found = matching.next().ok_or("device")?;
        if matching.next().is_some() {
            return Err("duplicate");
        }
        Ok(found)
    } else {
        host.default_input_device().ok_or("device")
    }
}

fn capture(
    cache: &mut crate::profiles::Cache,
    device: Option<String>,
    model: Option<PathBuf>,
    provider: Option<scribademon::external::Endpoint>,
    (suppress, pause): (bool, Option<u8>),
    level: Arc<AtomicU8>,
    end: mpsc::Sender<Finish>,
    signals: mpsc::Receiver<Finish>,
    opened: mpsc::Sender<()>,
    preview: Arc<Mutex<String>>,
) -> Outcome<Option<String>> {
    let device = selected(device)?;
    let format = device.default_input_config().map_err(|_| "device")?;
    let config = format.config();
    let buffer = Arc::new(Mutex::new(
        Input::new(
            config.sample_rate.0,
            config.channels as usize,
            model.is_some() || provider.is_some(),
        )
        .processing(suppress, pause),
    ));
    let output = buffer.clone();
    let failure = end.clone();
    let write = move |data: &[f32]| {
        if let Ok(mut input) = output.lock() {
            if input.samples().len() >= 16_000 * 60 * 30 {
                let _ = end.send(Finish::Failed("limit"));
                return;
            }
            input.push(data);
            if input.finished() {
                level.store(u8::MAX, Ordering::Release);
                let _ = end.send(Finish::Stop);
                return;
            }
            level.fetch_max(input.level(), Ordering::Relaxed);
        }
    };
    let failed = move |_| {
        let _ = failure.send(Finish::Failed("device"));
    };
    // WASAPI normally exposes shared-mode float samples.
    let stream = match format.sample_format() {
        cpal::SampleFormat::F32 => {
            device.build_input_stream(&config, move |data: &[f32], _| write(data), failed, None)
        }
        cpal::SampleFormat::I16 => {
            let mut converted = Vec::new();
            device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    converted.clear();
                    converted.extend(data.iter().map(|x| *x as f32 / 32768.));
                    write(&converted);
                },
                failed,
                None,
            )
        }
        _ => return Err("format"),
    }
    .map_err(|_| "device")?;
    stream.play().map_err(|_| "device")?;
    opened.send(()).map_err(|_| "expired")?;
    let loading = Instant::now();
    // With an external speech provider the local engine is not touched at
    // all: the Vosk model and runtime remain optional.
    let mut engine = if provider.is_some() {
        None
    } else if let Some(path) = model.as_ref() {
        if cache.as_ref().map(|(key, _)| key) != Some(path) {
            let loaded = Vosk::open(&runtime()?, path).map_err(|err| match err {
                SpeechError::EngineUnavailable => "runtime",
                _ => "model",
            })?;
            *cache = Some((path.clone(), loaded));
        }
        cache.as_mut().map(|(_, engine)| engine)
    } else {
        None
    };
    let mut decoder = engine
        .as_ref()
        .map(|engine| engine.stream())
        .transpose()
        .map_err(|_| "recognition")?;
    let mut compute = loading.elapsed();
    let mut cursor = 0;
    let finish = loop {
        match signals.recv_timeout(Duration::from_millis(250)) {
            Ok(signal) => break signal,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("device"),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(decoder) = decoder.as_mut() {
                    let chunk = {
                        let input = buffer.lock().map_err(|_| "device")?;
                        input.samples()[cursor..].to_vec()
                    };
                    if !chunk.is_empty() {
                        let started = Instant::now();
                        decoder.push(&chunk).map_err(|_| "recognition")?;
                        cursor += chunk.len();
                        *preview.lock().map_err(|_| "device")? =
                            decoder.preview().map_err(|_| "recognition")?;
                        compute += started.elapsed();
                    }
                }
            }
        }
    };
    drop(stream);
    match finish {
        Finish::Failed(reason) => Err(reason),
        Finish::Cancel => Ok(None),
        Finish::Stop => {
            let started = Instant::now();
            let mut input = Arc::try_unwrap(buffer)
                .map_err(|_| "device")?
                .into_inner()
                .map_err(|_| "device")?;
            let text = if let Some(endpoint) = provider.as_ref() {
                // External recognition replaces the local engine outright: a
                // local failure can never trigger this path and this path
                // never falls back to the local engine.
                use scribademon::external::{speech_call, wav_pcm16, Failure, Http};
                if suppress {
                    input.finish();
                }
                let language = model
                    .as_deref()
                    .and_then(scribademon::translation::model_language)
                    .map(scribademon::translation::Language::code);
                let wav = wav_pcm16(&input.samples(), 16_000);
                match speech_call(endpoint, &wav, language, &Http) {
                    Ok(text) => text,
                    // `Local` cannot happen for a chosen provider; treat it as
                    // a recognition failure rather than touching the network.
                    Err(Failure::Local) => return Err("recognition"),
                    Err(failure) => return Err(failure.code()),
                }
            } else if suppress {
                // The filter uses the complete recording to preserve quieter
                // syllables immediately before and after a louder frame.
                drop(decoder);
                input.finish();
                match engine.as_mut() {
                    Some(engine) => engine
                        .transcribe(input.samples())
                        .map_err(|_| "recognition")?,
                    None => String::new(),
                }
            } else if let Some(mut decoder) = decoder {
                decoder
                    .push(&input.samples()[cursor..])
                    .map_err(|_| "recognition")?;
                decoder.finish().map_err(|_| "recognition")?
            } else {
                String::new()
            };
            if model.is_some() || provider.is_some() {
                let latency = started.elapsed();
                crate::diagnostics::measured(input.samples().len(), compute + latency, latency);
            }
            Ok(Some(text))
        }
    }
}

/// The provider choice is exclusive, and a microphone test (`dictation ==
/// false`) never uses an external service even when one is configured.
fn speech_provider(
    dictation: bool,
    external: bool,
    endpoint: Option<scribademon::external::Endpoint>,
) -> Option<scribademon::external::Endpoint> {
    if dictation && external {
        endpoint
    } else {
        None
    }
}

#[tauri::command]
pub fn start_capture(
    state: State<'_, Recorder>,
    translation: State<'_, crate::translation_commands::Translation>,
    prefs: State<'_, Mutex<scribademon::Preferences>>,
    device: Option<String>,
    model: Option<String>,
    suppress: Option<bool>,
    pause: Option<u8>,
) -> Outcome<u32> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let mut guard = state.0.lock().map_err(|_| "device")?;
    if guard.is_some() {
        return Err("busy");
    }
    // The provider choice is exclusive: an external speech service replaces
    // the local Vosk model instead of running next to it.
    let model = model.map(PathBuf::from);
    // `model: None` is the microphone test (level only); a dictation always
    // carries a model argument, possibly an empty string for external speech.
    let dictation = model.is_some();
    let (speech_external, speech_endpoint) = {
        let guard = prefs.lock().map_err(|_| "device")?;
        let enabled = guard.external_enabled("speech").map_err(|_| "device")?;
        let endpoint = if enabled {
            Some(guard.external_endpoint("speech").map_err(|_| "device")?)
        } else {
            None
        };
        (enabled, endpoint)
    };
    let provider = speech_provider(dictation, speech_external, speech_endpoint);
    if provider.is_none() {
        if let Some(path) = model.as_ref() {
            if !matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
                if matches!(prefix.kind(), std::path::Prefix::Disk(_)))
                || !path.is_absolute()
                || !path.join("am/final.mdl").is_file()
                || !path.join("conf/model.conf").is_file()
            {
                return Err("model");
            }
            if !runtime()?.join("libvosk.dll").is_file() {
                return Err("runtime");
            }
        }
    }
    let anchor = if dictation {
        crate::delivery::Anchor::begin()
    } else {
        None
    };
    let speech = model
        .as_deref()
        .and_then(scribademon::translation::model_language);
    let layout = crate::translation_commands::foreground_language();
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let level = Arc::new(AtomicU8::new(0));
    let preview = Arc::new(Mutex::new(String::new()));
    let worker_preview = preview.clone();
    let meter = level.clone();
    let (end, signals) = mpsc::channel();
    let failures = end.clone();
    let (opened, ready) = mpsc::channel();
    let worker = thread::spawn(move || {
        crate::profiles::run(move |cache| {
            capture(
                cache,
                device,
                model,
                provider,
                (suppress.unwrap_or(false), pause),
                meter,
                failures,
                signals,
                opened,
                worker_preview,
            )
        })
    });
    if ready.recv().is_err() {
        return Err(worker.join().ok().and_then(Result::err).unwrap_or("device"));
    }
    *guard = Some(Session {
        anchor,
        id,
        level,
        end,
        worker,
        preview,
        dictation,
    });
    translation.remember(id, speech, layout);
    Ok(id)
}

#[tauri::command]
pub fn capture_preview(state: State<'_, Recorder>, id: u32) -> Outcome<String> {
    let guard = state.0.lock().map_err(|_| "device")?;
    let session = guard.as_ref().filter(|s| s.id == id).ok_or("expired")?;
    let preview = session.preview.lock().map_err(|_| "device")?.clone();
    Ok(preview)
}

#[tauri::command]
pub fn capture_level(state: State<'_, Recorder>, id: u32) -> Outcome<Option<u8>> {
    let mut guard = state.0.lock().map_err(|_| "device")?;
    let session = guard.as_mut().filter(|s| s.id == id).ok_or("expired")?;
    if session.anchor.as_ref().is_some_and(|a| !a.unchanged()) {
        session.anchor = None;
    }
    let finished = session.worker.is_finished();
    // The automatic stop marker must survive concurrent level polls.
    let Ok(level) = session
        .level
        .try_update(Ordering::AcqRel, Ordering::Acquire, |v| {
            (v != u8::MAX).then_some(0)
        })
    else {
        return Ok(None);
    };
    if finished {
        let worker = guard.take().ok_or("expired")?.worker;
        return Err(worker.join().ok().and_then(Result::err).unwrap_or("device"));
    }
    Ok(Some(level))
}

#[tauri::command]
pub fn cancel_capture(state: State<'_, Recorder>, id: u32) -> Outcome<()> {
    if let Ok(session) = state.take(id) {
        let _ = session.end.send(Finish::Cancel);
        let _ = session.worker.join();
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_capture(
    app: tauri::AppHandle,
    state: State<'_, Recorder>,
    id: u32,
) -> Outcome<String> {
    let mut session = state.take(id)?;
    if session.anchor.as_ref().is_some_and(|a| !a.unchanged()) {
        session.anchor = None;
    }
    let _ = session.end.send(Finish::Stop);
    tauri::async_runtime::spawn_blocking(move || {
        let text = session
            .worker
            .join()
            .map_err(|_| "device")??
            .ok_or("expired")?;
        use tauri::Manager;
        app.state::<crate::delivery::Delivery>()
            .ready(id, session.anchor);
        Ok(text)
    })
    .await
    .map_err(|_| "recognition")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use scribademon::external::Endpoint;

    #[test]
    fn microphone_test_and_local_choice_never_select_external_speech() {
        let endpoint = Endpoint {
            external: true,
            base_url: "http://127.0.0.1:1234/v1".to_owned(),
            model: "whisper-1".to_owned(),
            key: "sk-secret".to_owned(),
        };
        assert_eq!(speech_provider(true, false, None), None);
        // Level testing (`model: None` in start_capture) must stay local.
        assert_eq!(speech_provider(false, true, Some(endpoint.clone())), None);
        let provider = speech_provider(true, true, Some(endpoint.clone())).unwrap();
        assert_eq!(provider.model, "whisper-1");
        assert_eq!(provider.key, "sk-secret");
        assert_eq!(speech_provider(true, true, None), None);
    }
}
