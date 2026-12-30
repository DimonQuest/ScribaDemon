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
    /// Draft of the input place this session was started for. A result that
    /// outlives its field finishes here instead of being delivered.
    binding: Option<scribademon::drafts::Binding>,
    /// «Continue» was pressed on a place draft: the result always belongs to
    /// that draft, even when a field is focused.
    draft_only: bool,
    id: u32,
    level: Arc<AtomicU8>,
    end: mpsc::Sender<Finish>,
    worker: thread::JoinHandle<Outcome<Option<String>>>,
    preview: Arc<Mutex<String>>,
    dictation: bool,
}

/// Result of a finished capture. `saved` means the fragment was already put
/// into a draft and must never be delivered automatically. `place` names the
/// original input place when it is known; `conflict` explains a fallback
/// draft created instead of touching an edited or deleted place draft.
#[derive(serde::Serialize)]
pub struct End {
    text: String,
    place: Option<String>,
    saved: bool,
    conflict: Option<&'static str>,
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
pub(crate) fn cache() -> PathBuf {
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
            let mut models: Vec<String> = ["vosk-model-small-ru-0.22", "vosk-model-small-en-us-0.15"]
                .iter()
                .map(|name| root.join(name))
                .filter(|dir| dir.is_dir())
                .map(|dir| dir.display().to_string())
                .collect();
            // The Balanced profile model (GigaAM) lists next to the Vosk ones
            // so the model folder field can suggest it.
            if let Some(model) = crate::gigaam::model() {
                models.push(model.display().to_string());
            }
            return models;
        }
    }
    let mut models = Vec::new();
    if let Some(model) = crate::gigaam::model() {
        models.push(model.display().to_string());
    }
    models
}

/// Validates a model folder chosen by the user and reports which engine it
/// runs: `lite` for a Vosk folder, `balanced` for a GigaAM folder.
#[tauri::command]
pub fn speech_model_kind(path: String) -> Outcome<String> {
    let path = PathBuf::from(path.trim());
    if crate::gigaam::is_model(&path) {
        crate::gigaam::check(&path)?;
        return Ok("balanced".into());
    }
    let absolute = matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_)))
        && path.is_absolute();
    if !absolute
        || !path.join("am/final.mdl").is_file()
        || !path.join("conf/model.conf").is_file()
    {
        return Err("model");
    }
    Ok("lite".into())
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
    // A GigaAM model folder selects the Balanced engine: a local Python worker
    // transcribes the whole recording after Stop (no streaming preview and no
    // Vosk decoder). With an external speech provider the local engine is not
    // touched at all: the Vosk model and runtime remain optional.
    let gigaam = model.as_deref().is_some_and(crate::gigaam::is_model);
    let mut engine = if provider.is_some() || gigaam {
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
            } else if gigaam {
                // Balanced: the whole recording goes to the local GigaAM
                // worker; the noise filter uses the complete buffer too.
                if suppress {
                    input.finish();
                }
                let path = model.as_ref().ok_or("model")?;
                crate::gigaam::transcribe(path, input.samples())?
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

/// A model path normally means a dictation, except in the onboarding speed
/// test: that capture recognises audio for measurement but must never bind a
/// place or leave a draft/history row behind.
fn is_dictation(model_present: bool, measure: bool) -> bool {
    model_present && !measure
}

#[tauri::command]
pub fn start_capture(
    state: State<'_, Recorder>,
    translation: State<'_, crate::translation_commands::Translation>,
    drafts: State<'_, crate::draft_commands::Drafts>,
    session_drafts: State<'_, crate::draft_commands::SessionDrafts>,
    history: State<'_, crate::history_commands::History>,
    prefs: State<'_, Mutex<scribademon::Preferences>>,
    device: Option<String>,
    model: Option<String>,
    suppress: Option<bool>,
    pause: Option<u8>,
    place: Option<String>,
    measure: Option<bool>,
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
    // The onboarding speed test passes `measure: true` with a model so it can
    // recognize speech for timing without becoming a dictation.
    let dictation = is_dictation(model.is_some(), measure.unwrap_or(false));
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
            if crate::gigaam::is_model(path) {
                crate::gigaam::check(path)?;
            } else {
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
    }
    let anchor = if dictation {
        crate::delivery::Anchor::begin()
    } else {
        None
    };
    let explicit = place
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 512)
        .map(str::to_string);
    let draft_only = explicit.is_some();
    let (place, label) = match explicit {
        Some(place) => (Some(place), String::new()),
        None => (
            anchor.as_ref().and_then(crate::delivery::Anchor::place_key),
            anchor
                .as_ref()
                .and_then(crate::delivery::Anchor::label)
                .unwrap_or_default(),
        ),
    };
    // An explicit place from «Continue» wins, otherwise the session is bound to
    // the place captured with the anchor. A failing store never blocks dictation.
    let binding = place.as_deref().and_then(|place| {
        if !dictation {
            return None;
        }
        // If privacy state cannot be read, stay in memory instead of risking a
        // disk write while incognito might be on.
        let incognito = crate::draft_commands::incognito(&history).unwrap_or(true);
        if incognito {
            Some(session_drafts.lock().ok()?.bind_labeled(place, &label))
        } else {
            drafts
                .lock()
                .ok()?
                .bind_labeled(place, &label, scribademon::unix_now().ok()?)
                .ok()
        }
    });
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
        binding,
        draft_only,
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
pub async fn capture_level(app: tauri::AppHandle, id: u32) -> Outcome<Option<u8>> {
    // The place check may run UI Automation; keep it off the main thread so
    // the 100 ms level poll cannot stall window events.
    tauri::async_runtime::spawn_blocking(move || capture_level_now(&app, id))
        .await
        .map_err(|_| "device")?
}

fn capture_level_now(app: &tauri::AppHandle, id: u32) -> Outcome<Option<u8>> {
    use tauri::Manager;
    let state = app.state::<Recorder>();
    let mut guard = state.0.lock().map_err(|_| "device")?;
    let session = guard.as_mut().filter(|s| s.id == id).ok_or("expired")?;
    if session.anchor.as_ref().is_some_and(|a| !a.unchanged()) {
        // The input place changed: stop the capture so the recorded fragment
        // can be finished into the original place draft, never into the new
        // field. stop_capture performs the finalization.
        session.anchor = None;
        let _ = session.end.send(Finish::Stop);
        return Ok(None);
    }
    if session.worker.is_finished() {
        // The worker stopped on its own: an automatic silence stop, the
        // 30-minute limit or a failure. The frontend sees `null` and calls
        // stop_capture, which joins the worker and returns the text or the
        // actual reason. Taking the session here would let a concurrent poll
        // report the same event as a spurious "expired"/"device" error.
        return Ok(None);
    }
    // The automatic stop marker must survive concurrent level polls.
    let Ok(level) = session
        .level
        .try_update(Ordering::AcqRel, Ordering::Acquire, |v| {
            (v != u8::MAX).then_some(0)
        })
    else {
        return Ok(None);
    };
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
) -> Outcome<End> {
    let mut session = state.take(id)?;
    if session.anchor.as_ref().is_some_and(|a| !a.confirmed()) {
        session.anchor = None;
    }
    let _ = session.end.send(Finish::Stop);
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let text = session
            .worker
            .join()
            .map_err(|_| "device")??
            .ok_or("expired")?;
        let anchor = session.anchor;
        let drafts = app.state::<crate::draft_commands::Drafts>();
        let memory = app.state::<crate::draft_commands::SessionDrafts>();
        let history = app.state::<crate::history_commands::History>();
        // If privacy state cannot be read, stay in memory rather than risk a
        // disk write while incognito might be on.
        let incognito = crate::draft_commands::incognito(&history).unwrap_or(true);
        let save_unplaced = |fragment: &str, in_memory: bool| -> Outcome<i64> {
            if in_memory {
                memory.lock().map_err(|_| "store")?.save(None, "", fragment, 0)
            } else {
                drafts.lock().map_err(|_| "store")?.save(
                    None,
                    "",
                    fragment,
                    0,
                    scribademon::unix_now()?,
                )
            }
        };
        // A changed input place (or an explicit «Continue» on a draft) finishes
        // the recorded fragment into its own draft, never into the new field.
        if let Some(binding) = &session.binding {
            if session.draft_only || anchor.is_none() {
                if text.trim().is_empty() {
                    return Ok(End {
                        text,
                        place: Some(binding.place().to_string()),
                        saved: true,
                        conflict: None,
                    });
                }
                let saved: Outcome<i64> = if binding.in_memory() {
                    // A session started in incognito stays in memory even if
                    // incognito was switched off before it finished.
                    memory.lock().map_err(|_| "store")?.finish(binding, &text)
                } else if incognito {
                    // Incognito was enabled after the session started: the
                    // fragment must not be written to the encrypted store.
                    let mut store = memory.lock().map_err(|_| "store")?;
                    let fresh = store.bind_labeled(binding.place(), binding.label());
                    store.finish(&fresh, &text)
                } else {
                    drafts.lock().map_err(|_| "store")?.finish(
                        binding,
                        &text,
                        scribademon::unix_now()?,
                    )
                };
                return Ok(match saved {
                    Ok(_) => End {
                        text,
                        place: Some(binding.place().to_string()),
                        saved: true,
                        conflict: None,
                    },
                    Err(conflict) => {
                        // Edited or deleted draft: never overwrite or resurrect
                        // it. Preserve the late fragment as its own editable draft.
                        let fallback =
                            save_unplaced(&text, binding.in_memory() || incognito);
                        End {
                            text,
                            place: Some(binding.place().to_string()),
                            saved: fallback.is_ok(),
                            conflict: Some(conflict),
                        }
                    }
                });
            }
        }
        if let Some(binding) = &session.binding {
            app.state::<crate::delivery::Delivery>()
                .remember_binding(id, binding.clone());
        }
        app.state::<crate::delivery::Delivery>()
            .ready(id, anchor);
        Ok(End {
            text,
            place: None,
            saved: false,
            conflict: None,
        })
    })
    .await
    .map_err(|_| "recognition")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use scribademon::external::Endpoint;

    #[test]
    fn onboarding_speed_test_is_not_a_dictation() {
        assert!(!is_dictation(true, true));
        assert!(!is_dictation(false, false));
        assert!(is_dictation(true, false));
    }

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
