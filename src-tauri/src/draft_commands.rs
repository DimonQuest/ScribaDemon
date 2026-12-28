use scribademon::drafts::{Draft, DraftStore, MemoryDrafts};
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::State;

pub type Drafts = Mutex<DraftStore>;
/// Incognito drafts: memory only, managed alongside the encrypted store.
pub type SessionDrafts = Mutex<MemoryDrafts>;

fn now() -> Result<i64, &'static str> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock")?
        .as_secs();
    seconds.try_into().map_err(|_| "clock")
}

fn incognito(history: &crate::history_commands::History) -> Result<bool, &'static str> {
    Ok(history.lock().map_err(|_| "store")?.privacy()?.incognito)
}

#[tauri::command]
pub fn list_drafts(
    store: State<'_, Drafts>,
    session: State<'_, SessionDrafts>,
) -> Result<(u16, Vec<Draft>), &'static str> {
    let mut rows = session.lock().map_err(|_| "store")?.list();
    rows.extend(store.lock().map_err(|_| "store")?.list(now()?)?);
    let retention = store.lock().map_err(|_| "store")?.retention()?;
    Ok((retention, rows))
}

#[tauri::command]
pub fn save_draft(
    store: State<'_, Drafts>,
    session: State<'_, SessionDrafts>,
    history: State<'_, crate::history_commands::History>,
    id: Option<i64>,
    title: String,
    text: String,
) -> Result<i64, &'static str> {
    if incognito(&history)? {
        // Incognito never writes to disk: edits to an existing on-disk draft
        // are refused instead of silently persisted.
        if id.is_some_and(|id| id > 0) {
            return Err("incognito");
        }
        return session.lock().map_err(|_| "store")?.save(id, &title, &text);
    }
    store.lock().map_err(|_| "store")?.save(id, &title, &text, now()?)
}

#[tauri::command]
pub fn delete_draft(
    store: State<'_, Drafts>,
    session: State<'_, SessionDrafts>,
    id: i64,
) -> Result<(), &'static str> {
    if id < 0 {
        return session.lock().map_err(|_| "store")?.delete(id);
    }
    store.lock().map_err(|_| "store")?.delete(id)
}

#[tauri::command]
pub fn draft_retention(store: State<'_, Drafts>, days: u16) -> Result<(), &'static str> {
    let store = store.lock().map_err(|_| "store")?;
    store.set_retention(days)?;
    store.list(now()?).map(|_| ())
}
