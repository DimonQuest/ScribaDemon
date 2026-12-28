use scribademon::drafts::{Draft, DraftStore};
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::State;

pub type Drafts = Mutex<DraftStore>;

pub(crate) fn now() -> Result<i64, &'static str> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock")?
        .as_secs();
    seconds.try_into().map_err(|_| "clock")
}

#[tauri::command]
pub fn list_drafts(store: State<'_, Drafts>) -> Result<(u16, Vec<Draft>), &'static str> {
    let store = store.lock().map_err(|_| "store")?;
    Ok((store.retention()?, store.list(now()?)?))
}

#[tauri::command]
pub fn save_draft(
    store: State<'_, Drafts>,
    id: Option<i64>,
    title: String,
    text: String,
) -> Result<i64, &'static str> {
    store
        .lock()
        .map_err(|_| "store")?
        .save(id, &title, &text, now()?)
}

#[tauri::command]
pub fn delete_draft(store: State<'_, Drafts>, id: i64) -> Result<(), &'static str> {
    store.lock().map_err(|_| "store")?.delete(id)
}

#[tauri::command]
pub fn draft_retention(store: State<'_, Drafts>, days: u16) -> Result<(), &'static str> {
    let store = store.lock().map_err(|_| "store")?;
    store.set_retention(days)?;
    store.list(now()?).map(|_| ())
}

fn valid_place(place: &str) -> Result<(), &'static str> {
    if place.trim().is_empty() || place.len() > 512 {
        return Err("place");
    }
    Ok(())
}

#[tauri::command]
pub fn place_draft(store: State<'_, Drafts>, place: String) -> Result<Option<Draft>, &'static str> {
    valid_place(&place)?;
    store.lock().map_err(|_| "store")?.place_draft(&place, now()?)
}

#[tauri::command]
pub fn save_place_draft(
    store: State<'_, Drafts>,
    place: String,
    title: String,
    text: String,
) -> Result<i64, &'static str> {
    valid_place(&place)?;
    store
        .lock()
        .map_err(|_| "store")?
        .save_place(&place, &title, &text, now()?)
}

#[tauri::command]
pub fn delete_place_draft(store: State<'_, Drafts>, place: String) -> Result<(), &'static str> {
    valid_place(&place)?;
    store.lock().map_err(|_| "store")?.delete_place(&place)
}
