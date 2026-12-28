//! Tauri side of the external API settings: the per-operation provider
//! choice, the address/model/key triple, the connection probe and the
//! text-only enhancement call. The key enters here, is protected with
//! Windows DPAPI inside `Preferences` and is never returned to the UI.

use scribademon::{
    external::{self, EndpointInput, SettingsInput, StateView},
    Preferences,
};
use std::sync::Mutex;
use tauri::State;

type Outcome<T> = Result<T, &'static str>;

#[tauri::command]
pub fn external_state(prefs: State<'_, Mutex<Preferences>>) -> Outcome<StateView> {
    let settings = prefs
        .lock()
        .map_err(|_| "busy")?
        .external_settings()
        .map_err(|_| "disk")?;
    Ok(StateView::from(&settings))
}

#[tauri::command]
pub fn set_external_settings(
    prefs: State<'_, Mutex<Preferences>>,
    settings: SettingsInput,
) -> Outcome<()> {
    let guard = prefs.lock().map_err(|_| "busy")?;
    let current = guard.external_settings().map_err(|_| "disk")?;
    let cleaned = settings.apply(&current).map_err(|failure| failure.code())?;
    guard
        .set_external_settings(&cleaned)
        .map_err(|_| "disk")
}

/// `GET {base}/models` through the configured provider; reports a fixed
/// status code so no response body or secret reaches the UI. When the UI
/// supplies an unsaved draft endpoint, that draft is probed instead, so the
/// connection test works before saving the form.
#[tauri::command]
pub fn external_probe(
    prefs: State<'_, Mutex<Preferences>>,
    operation: String,
    endpoint: Option<EndpointInput>,
) -> Outcome<String> {
    if !external::OPERATIONS.contains(&operation.as_str()) {
        return Err("operation");
    }
    let guard = prefs.lock().map_err(|_| "busy")?;
    let stored = guard
        .external_endpoint(&operation)
        .map_err(|_| "disk")?;
    let candidate = match endpoint {
        Some(input) => external::merge_endpoint(&stored, input),
        None => stored,
    };
    if !candidate.external {
        return Err("local");
    }
    external::probe(&candidate, &external::Http)
        .map(|()| "ok".to_owned())
        .map_err(|failure| failure.code())
}

const ENHANCE_SYSTEM: &str = "Improve the text: fix punctuation, capitalisation \
and spacing. Keep the language and the meaning. Reply with the improved text only.";

/// Text enhancement through the chosen provider. `Err("local")` means the
/// operation runs locally, so the caller applies its own formatting and no
/// request is built.
#[tauri::command]
pub fn enhance_text(
    prefs: State<'_, Mutex<Preferences>>,
    text: String,
) -> Outcome<String> {
    let guard = prefs.lock().map_err(|_| "busy")?;
    if !guard.external_enabled("enhance").map_err(|_| "disk")? {
        return Err("local");
    }
    let endpoint = guard
        .external_endpoint("enhance")
        .map_err(|_| "disk")?;
    external::text_call(&endpoint, ENHANCE_SYSTEM, &text, &external::Http)
        .map_err(|failure| failure.code())
}
