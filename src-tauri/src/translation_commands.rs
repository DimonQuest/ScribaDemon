//! Tauri side of the local translation: the active dictation's speech
//! language, the foreground field's keyboard layout, the configured worker
//! paths, and the cached Python worker process.

use scribademon::{
    translation::{self, Language, Plan, Settings, Translator, TranslatorConfig},
    Preferences,
};
use serde::Serialize;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager, State};

/// Bound for one worker request; the first request also loads the model.
const WORKER_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Clone, Copy)]
struct Context {
    session: u32,
    speech: Option<Language>,
    layout: Option<Language>,
}

struct Cached {
    key: String,
    translator: Translator,
}

/// Per-session translation context and the warm worker process.
#[derive(Default)]
pub struct Translation {
    context: Mutex<Option<Context>>,
    worker: Mutex<Option<Cached>>,
}

impl Translation {
    /// Remember the language of the model and of the intended field when a
    /// dictation starts. Sampling at start keeps the target field's layout
    /// even when the user later moves focus before stopping.
    pub fn remember(&self, session: u32, speech: Option<Language>, layout: Option<Language>) {
        if let Ok(mut context) = self.context.lock() {
            *context = Some(Context {
                session,
                speech,
                layout,
            });
        }
    }
}

/// Keyboard layout language of the foreground window's input thread.
pub(crate) fn foreground_language() -> Option<Language> {
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::GetKeyboardLayout,
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    let window = unsafe { GetForegroundWindow() };
    if window.is_null() {
        return None;
    }
    let thread = unsafe { GetWindowThreadProcessId(window, std::ptr::null_mut()) };
    if thread == 0 {
        return None;
    }
    let layout = unsafe { GetKeyboardLayout(thread) };
    Language::from_primary((layout as usize & 0xffff) as u16)
}

struct Resolved {
    python: PathBuf,
    worker: PathBuf,
    models: PathBuf,
    env: Vec<(OsString, OsString)>,
    reason: Option<&'static str>,
}

impl Resolved {
    fn available(&self) -> bool {
        self.reason.is_none()
    }

    fn key(&self) -> String {
        format!(
            "{}|{}|{}|{:?}",
            self.python.display(),
            self.worker.display(),
            self.models.display(),
            self.env
        )
    }

    fn config(&self) -> TranslatorConfig {
        TranslatorConfig {
            program: self.python.clone(),
            args: vec![
                self.worker.clone().into_os_string(),
                self.models.clone().into_os_string(),
            ],
            env: self.env.clone(),
            timeout: WORKER_TIMEOUT,
        }
    }
}

fn models_present(root: &Path) -> bool {
    ["ru-en", "en-ru"]
        .iter()
        .all(|pair| root.join(pair).join("pytorch_model.bin").is_file())
}

fn repo_root() -> Option<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn resolve(settings: &Settings) -> Resolved {
    let repo = repo_root();
    let exe = exe_dir();

    let worker = if !settings.worker.trim().is_empty() {
        Some(PathBuf::from(settings.worker.trim()))
    } else {
        let mut candidates = Vec::new();
        if let Some(repo) = repo.as_ref() {
            candidates.push(repo.join("tools").join("translation").join("worker.py"));
        }
        if let Some(exe) = exe.as_ref() {
            candidates.push(exe.join("tools").join("translation").join("worker.py"));
            candidates.push(exe.join("worker.py"));
        }
        candidates.into_iter().find(|path| path.is_file())
    };

    let models = if !settings.models.trim().is_empty() {
        Some(PathBuf::from(settings.models.trim()))
    } else {
        let mut candidates = Vec::new();
        if let Some(repo) = repo.as_ref() {
            candidates.push(repo.join("work").join("mt"));
            candidates.push(repo.join("work").join("cache").join("translation"));
        }
        if let Some(exe) = exe.as_ref() {
            candidates.push(exe.join("models").join("translation"));
        }
        candidates
            .into_iter()
            .find(|path| models_present(path))
    };

    let mut env = Vec::new();
    let python = if !settings.python.trim().is_empty() {
        Some(PathBuf::from(settings.python.trim()))
    } else {
        let mut found = None;
        if let Some(repo) = repo.as_ref() {
            for candidate in [
                repo.join("work").join("mt-env").join("Scripts").join("python.exe"),
                repo.join("work")
                    .join("cache")
                    .join("translation")
                    .join("env")
                    .join("Scripts")
                    .join("python.exe"),
            ] {
                if candidate.is_file() {
                    found = Some(candidate);
                    break;
                }
            }
            if found.is_none() {
                let giga = repo
                    .join("work")
                    .join("cache")
                    .join("giga")
                    .join("env")
                    .join("Scripts")
                    .join("python.exe");
                let packages = repo
                    .join("work")
                    .join("cache")
                    .join("translation")
                    .join("packages");
                if giga.is_file() && packages.join("transformers").is_dir() {
                    found = Some(giga);
                    env.push((
                        OsString::from("PYTHONPATH"),
                        packages.into_os_string(),
                    ));
                }
            }
        }
        found
    };

    let reason = if python.as_ref().is_none_or(|path| !path.is_file()) {
        Some("python")
    } else if worker.as_ref().is_none_or(|path| !path.is_file()) {
        Some("worker")
    } else if models.as_ref().is_none_or(|path| !models_present(path)) {
        Some("models")
    } else {
        None
    };

    Resolved {
        python: python.unwrap_or_default(),
        worker: worker.unwrap_or_default(),
        models: models.unwrap_or_default(),
        env,
        reason,
    }
}

#[derive(Serialize)]
pub struct SettingsView {
    settings: Settings,
    python: String,
    worker: String,
    models: String,
    available: bool,
    reason: Option<&'static str>,
    speech: Option<&'static str>,
    layout: Option<&'static str>,
    target: Option<&'static str>,
}

#[derive(Serialize)]
pub struct TranslationResult {
    text: String,
    status: &'static str,
    translated: bool,
    speech: Option<&'static str>,
    layout: Option<&'static str>,
    target: Option<&'static str>,
}

#[tauri::command]
pub fn set_translation_settings(
    prefs: State<'_, Mutex<Preferences>>,
    translation: State<'_, Translation>,
    settings: Settings,
) -> Result<(), &'static str> {
    let cleaned = Settings {
        enabled: settings.enabled,
        python: settings.python.trim().to_owned(),
        worker: settings.worker.trim().to_owned(),
        models: settings.models.trim().to_owned(),
    };
    prefs
        .lock()
        .map_err(|_| "busy")?
        .set_translation_settings(&cleaned)
        .map_err(|_| "disk")?;
    if let Ok(mut worker) = translation.worker.lock() {
        *worker = None;
    }
    Ok(())
}

#[tauri::command]
pub fn translation_state(
    prefs: State<'_, Mutex<Preferences>>,
    model: Option<String>,
) -> Result<SettingsView, &'static str> {
    let settings = prefs
        .lock()
        .map_err(|_| "busy")?
        .translation_settings()
        .map_err(|_| "disk")?;
    let resolved = resolve(&settings);
    let speech = model.as_deref().map(Path::new).and_then(translation::model_language);
    let layout = foreground_language();
    let plan = translation::plan(settings.enabled, speech, layout);
    let target = match plan {
        Plan::Translate { target, .. } => Some(target),
        _ => None,
    };
    Ok(SettingsView {
        settings,
        python: resolved.python.display().to_string(),
        worker: resolved.worker.display().to_string(),
        models: resolved.models.display().to_string(),
        available: resolved.available(),
        reason: resolved.reason,
        speech: speech.map(Language::code),
        layout: layout.map(Language::code),
        target: target.map(Language::code),
    })
}

fn translate_blocking(
    app: &AppHandle,
    session: u32,
    text: &str,
) -> Result<TranslationResult, &'static str> {
    let state = app.state::<Translation>();
    let context = state
        .context
        .lock()
        .map_err(|_| "busy")?
        .and_then(|context| (context.session == session).then_some(context));
    let Some(context) = context else {
        return Ok(TranslationResult {
            text: text.to_owned(),
            status: "expired",
            translated: false,
            speech: None,
            layout: None,
            target: None,
        });
    };
    let settings = {
        let prefs = app.state::<Mutex<Preferences>>();
        let guard = prefs.lock().map_err(|_| "busy")?;
        guard.translation_settings().map_err(|_| "disk")?
    };
    let plan = translation::plan(settings.enabled, context.speech, context.layout);
    let target = match plan {
        Plan::Translate { target, .. } => Some(target),
        _ => None,
    };
    let mut worker = state.worker.lock().map_err(|_| "busy")?;
    let outcome = match plan {
        Plan::Translate { .. } => {
            let resolved = resolve(&settings);
            if resolved.available() {
                let key = resolved.key();
                if worker.as_ref().is_none_or(|cached| cached.key != key) {
                    *worker = Some(Cached {
                        key,
                        translator: Translator::new(resolved.config()),
                    });
                }
                let translator = worker.as_mut().map(|cached| &mut cached.translator);
                translation::apply(plan, text, translator)
            } else {
                translation::apply(plan, text, None)
            }
        }
        _ => translation::apply(plan, text, None),
    };
    drop(worker);
    Ok(TranslationResult {
        text: outcome.text,
        status: outcome.status,
        translated: outcome.translated,
        speech: context.speech.map(Language::code),
        layout: context.layout.map(Language::code),
        target: target.map(Language::code),
    })
}

#[tauri::command]
pub async fn translate_text(
    app: AppHandle,
    session: u32,
    text: String,
) -> Result<TranslationResult, &'static str> {
    tauri::async_runtime::spawn_blocking(move || translate_blocking(&app, session, &text))
        .await
        .map_err(|_| "translation")?
}
