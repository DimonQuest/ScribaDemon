//! Tauri commands for the update check, the persisted toggle and the
//! consented download/install step. Network and process work always runs on a
//! blocking worker so the window and startup are never held up by GitHub.

use scribademon::updates::{self, ErrorCode, Status};
use scribademon::Preferences;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

pub type Store = Mutex<Preferences>;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Version compiled into the binary, shown on the About page and compared with
/// the latest release tag.
#[tauri::command]
pub fn app_version() -> &'static str {
    VERSION
}

#[tauri::command]
pub fn update_checks_enabled(store: State<'_, Store>) -> Result<bool, ErrorCode> {
    let store = store.lock().map_err(|_| ErrorCode::Internal)?;
    store
        .update_checks_enabled()
        .map_err(|_| ErrorCode::Internal)
}

#[tauri::command]
pub fn set_update_checks(store: State<'_, Store>, enabled: bool) -> Result<(), ErrorCode> {
    let store = store.lock().map_err(|_| ErrorCode::Internal)?;
    store
        .set_update_checks_enabled(enabled)
        .map_err(|_| ErrorCode::Internal)
}

/// Performs one check. The persisted toggle is the single source of truth: when
/// it is off the command returns `disabled` and makes no request.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Status, ErrorCode> {
    tauri::async_runtime::spawn_blocking(move || {
        let enabled = {
            let store = app.state::<Store>();
            let store = store.lock().map_err(|_| ErrorCode::Internal)?;
            store
                .update_checks_enabled()
                .map_err(|_| ErrorCode::Internal)?
        };
        Ok::<_, ErrorCode>(updates::check(VERSION, enabled))
    })
    .await
    .map_err(|_| ErrorCode::Internal)?
}

/// Opens the release page in the default browser when a release has no
/// installer asset (or the user prefers the browser).
#[tauri::command]
pub fn open_update_page(url: String) -> Result<(), ErrorCode> {
    updates::open_url(&url)
}

/// Downloads and starts the NSIS installer. Nothing happens unless the UI
/// passes `confirmed = true`, which it only does after the explicit second
/// confirmation step. The installer itself is started interactively; no silent
/// install switch is ever added.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    url: String,
    confirmed: bool,
) -> Result<(), ErrorCode> {
    let name = updates::prepare_install(confirmed, &url)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app
            .path()
            .app_cache_dir()
            .map_err(|_| ErrorCode::Io)?
            .join("updates");
        let target = dir.join(name);
        let token = updates::configured_token();
        updates::download(&url, token.as_deref(), &target)?;
        updates::run_installer(&target)
    })
    .await
    .map_err(|_| ErrorCode::Internal)?
}
