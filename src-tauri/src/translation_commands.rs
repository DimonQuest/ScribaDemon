//! Tauri side of the local translation: the active dictation's speech
//! language, the foreground field's keyboard layout, the configured worker
//! paths, and the cached Python worker process.

use scribademon::{
    external,
    translation::{self, Language, Plan, Settings, Translator, TranslatorConfig},
    Preferences,
};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager, State};

/// Bound for one worker request; the first request also loads the model.
const WORKER_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone, Copy)]
struct Context {
    session: u32,
    speech: Option<Language>,
    layout: Option<Language>,
}

struct Cached {
    config: TranslatorConfig,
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

fn repo_root() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(Path::to_path_buf)
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn resolve(settings: &Settings) -> translation::Resolved {
    translation::resolve(
        settings,
        repo_root().as_deref(),
        exe_dir().as_deref(),
        std::env::var_os("PATH").as_deref(),
    )
}

#[derive(Serialize)]
struct ResolvedPaths {
    python: String,
    worker: String,
    models: String,
}

#[derive(Serialize)]
struct LanguageRoute {
    speech: Option<&'static str>,
    layout: Option<&'static str>,
    target: Option<&'static str>,
}

impl LanguageRoute {
    fn new(speech: Option<Language>, layout: Option<Language>, target: Option<Language>) -> Self {
        Self {
            speech: speech.map(Language::code),
            layout: layout.map(Language::code),
            target: target.map(Language::code),
        }
    }
}

#[derive(Serialize)]
pub struct SettingsView {
    settings: Settings,
    resolved: ResolvedPaths,
    available: bool,
    reason: Option<&'static str>,
    status: &'static str,
    /// True when translation is sent to the configured external service.
    external: bool,
    #[serde(flatten)]
    route: LanguageRoute,
}

#[derive(Serialize)]
pub struct TranslationResult {
    text: String,
    status: &'static str,
    translated: bool,
    external: bool,
    #[serde(flatten)]
    route: LanguageRoute,
}

fn target_of(plan: Plan) -> Option<Language> {
    match plan {
        Plan::Translate { target, .. } => Some(target),
        _ => None,
    }
}

#[tauri::command]
pub fn set_translation_settings(
    prefs: State<'_, Mutex<Preferences>>,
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
        .map_err(|_| "disk")
}

#[tauri::command]
pub fn translation_state(
    prefs: State<'_, Mutex<Preferences>>,
    model: Option<String>,
) -> Result<SettingsView, &'static str> {
    let (settings, external_translation) = {
        let guard = prefs.lock().map_err(|_| "busy")?;
        (
            guard.translation_settings().map_err(|_| "disk")?,
            guard.external_enabled("translation").map_err(|_| "disk")?,
        )
    };
    let resolved = resolve(&settings);
    let speech = model
        .as_deref()
        .map(Path::new)
        .and_then(translation::model_language);
    let layout = foreground_language();
    let plan = translation::plan(settings.enabled, speech, layout);
    // A chosen external provider is ready without the local worker, so the
    // local discovery result must not mark the translation unavailable.
    let status = match plan {
        Plan::Translate { .. } if !external_translation && !resolved.available() => "unavailable",
        other => other.status(),
    };
    Ok(SettingsView {
        settings,
        resolved: ResolvedPaths {
            python: resolved.python.display().to_string(),
            worker: resolved.worker.display().to_string(),
            models: resolved.models.display().to_string(),
        },
        available: resolved.available(),
        reason: resolved.reason,
        status,
        external: external_translation,
        route: LanguageRoute::new(speech, layout, target_of(plan)),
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
            external: false,
            route: LanguageRoute::new(None, None, None),
        });
    };
    let (settings, provider) = {
        let prefs = app.state::<Mutex<Preferences>>();
        let guard = prefs.lock().map_err(|_| "busy")?;
        let settings = guard.translation_settings().map_err(|_| "disk")?;
        // Only an explicitly chosen external provider needs its key
        // decrypted; a local run must not depend on that secret.
        let provider = if guard.external_enabled("translation").map_err(|_| "disk")? {
            Some(guard.external_endpoint("translation").map_err(|_| "disk")?)
        } else {
            None
        };
        (settings, provider)
    };
    let plan = translation::plan(settings.enabled, context.speech, context.layout);
    let mut worker = state.worker.lock().map_err(|_| "busy")?;
    let outcome = match plan {
        Plan::Translate { source, target } => {
            if let Some(endpoint) = provider.as_ref() {
                // The provider choice is exclusive: an external translation
                // never falls back to the local worker, and a local one never
                // reaches out.
                let prompt = format!(
                    "Translate from {} to {}. Reply with the translation only.",
                    source.code(),
                    target.code()
                );
                let answer =
                    external::text_answer(external::text_call(endpoint, &prompt, text, &external::Http), text);
                translation::Answer {
                    text: answer.text,
                    status: answer.status,
                    translated: answer.translated,
                }
            } else {
                let resolved = resolve(&settings);
                if resolved.available() {
                    let config = resolved.config(WORKER_TIMEOUT);
                    if worker
                        .as_ref()
                        .is_none_or(|cached| cached.config != config)
                    {
                        *worker = Some(Cached {
                            translator: Translator::new(config.clone()),
                            config,
                        });
                    }
                    let translator = worker.as_mut().map(|cached| &mut cached.translator);
                    translation::apply(plan, text, translator)
                } else {
                    translation::apply(plan, text, None)
                }
            }
        }
        _ => translation::apply(plan, text, None),
    };
    drop(worker);
    Ok(TranslationResult {
        text: outcome.text,
        status: outcome.status,
        translated: outcome.translated,
        external: provider.is_some(),
        route: LanguageRoute::new(context.speech, context.layout, target_of(plan)),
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
