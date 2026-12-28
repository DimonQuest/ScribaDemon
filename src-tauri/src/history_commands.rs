use scribademon::history::{Entry, HistoryStore, Privacy};
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::State;

pub type History = Mutex<HistoryStore>;

fn now() -> Result<i64, &'static str> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock")?
        .as_secs();
    seconds.try_into().map_err(|_| "clock")
}

#[tauri::command]
pub fn list_history(store: State<'_, History>) -> Result<(Privacy, Vec<Entry>), &'static str> {
    let store = store.lock().map_err(|_| "store")?;
    Ok((store.privacy()?, store.list()?))
}

/// Returns whether the result was stored. Never writes while history is off
/// or incognito is on.
#[tauri::command]
pub fn add_history(store: State<'_, History>, text: String) -> Result<bool, &'static str> {
    let store = store.lock().map_err(|_| "store")?;
    Ok(store.add(&text, now()?)?.is_some())
}

#[tauri::command]
pub fn clear_history(store: State<'_, History>) -> Result<(), &'static str> {
    store.lock().map_err(|_| "store")?.clear()
}

#[tauri::command]
pub fn set_history_enabled(store: State<'_, History>, enabled: bool) -> Result<(), &'static str> {
    store.lock().map_err(|_| "store")?.set_history_enabled(enabled)
}

#[tauri::command]
pub fn set_incognito(store: State<'_, History>, enabled: bool) -> Result<(), &'static str> {
    store.lock().map_err(|_| "store")?.set_incognito(enabled)
}

#[tauri::command]
pub fn set_telemetry(store: State<'_, History>, enabled: bool) -> Result<(), &'static str> {
    store.lock().map_err(|_| "store")?.set_telemetry(enabled)
}
