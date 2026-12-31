#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod draft_commands;
mod balanced;
mod folders;
mod gigaam;
mod spell;
mod external_commands;
mod history_commands;
mod microphone;
mod profiles;
mod delivery;
mod place_capture;
mod catalog;
mod overlay;
mod hotkeys;
mod translation_commands;
mod update_commands;
use scribademon::Preferences;
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;

type Store = Mutex<Preferences>;

#[tauri::command]
fn start_hidden(store: State<'_, Store>) -> Result<bool, String> {
    store.lock().map_err(|e| e.to_string())?.start_hidden().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_start_hidden(store: State<'_, Store>, enabled: bool) -> Result<(), String> {
    store.lock().map_err(|e| e.to_string())?.set_start_hidden(enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let startup = app.autolaunch();
    if enabled { startup.enable() } else { startup.disable() }.map_err(|e| e.to_string())
}

#[tauri::command]
fn onboarding_state(store: State<'_, Store>) -> Result<scribademon::Onboarding, String> {
    store.lock().map_err(|e| e.to_string())?.onboarding().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_onboarding(
    store: State<'_, Store>,
    onboarding: scribademon::Onboarding,
) -> Result<(), String> {
    store
        .lock()
        .map_err(|e| e.to_string())?
        .set_onboarding(&onboarding)
        .map_err(|e| e.to_string())
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .manage(microphone::Recorder::default())
        .manage(delivery::Delivery::default())
        .manage(hotkeys::Hotkeys::new())
        .manage(translation_commands::Translation::default())
        .invoke_handler(tauri::generate_handler![
            draft_commands::list_drafts, draft_commands::save_draft,
            draft_commands::delete_draft, draft_commands::draft_retention,
            draft_commands::place_draft, draft_commands::save_place_draft,
            draft_commands::delete_place_draft,
            delivery::focused_place, delivery::prepare_place_draft,
            delivery::insert_place_draft, delivery::hold_place_draft,
            history_commands::list_history, history_commands::add_history,
            history_commands::clear_history, history_commands::set_history_enabled,
            history_commands::set_incognito, history_commands::set_telemetry,
            diagnostics::diagnostics,
            profiles::set_retention,
            overlay::place_overlay,
            overlay::overlay_drag,
            overlay::overlay_position,
            folders::browse_folder,
            spell::spell_check,
            microphone::speech_model_kind,
            gigaam::gigaam_model,
            gigaam::gigaam_prewarm,
            balanced::balanced_addon_status,
            balanced::balanced_addon_start,
            balanced::balanced_addon_cancel,
            start_hidden, set_start_hidden, autostart, set_autostart,
            onboarding_state, set_onboarding,
            catalog::model_status, catalog::model_action,
            microphone::microphones, microphone::local_speech_models,
            microphone::start_capture, microphone::capture_level, microphone::capture_preview,
            microphone::cancel_capture, microphone::stop_capture, delivery::deliver_capture,
            hotkeys::configure_hotkeys, hotkeys::capture_indicator,
            translation_commands::set_translation_settings,
            translation_commands::translation_state,
            translation_commands::translate_text,
            update_commands::app_version,
            update_commands::update_checks_enabled,
            update_commands::set_update_checks,
            update_commands::update_check,
            update_commands::open_update_page,
            update_commands::install_update,
            external_commands::external_state,
            external_commands::set_external_settings,
            external_commands::external_probe,
            external_commands::enhance_text
        ])
        .setup(|app| {
            let path = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&path)?;
            let bundled = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join("models")));
            app.manage(
                scribademon::models::Store::open(&path.join("models"))
                    .map_err(std::io::Error::other)?
                    .with_bundled(bundled),
            );
            app.manage(scribademon::models::Jobs::default());
            let settings = Preferences::open(&path.join("settings.sqlite"))?;
            let hidden = settings.start_hidden()?;
            app.manage(Mutex::new(settings));
            let drafts = scribademon::drafts::DraftStore::open(&path.join("drafts.sqlite"))
                .map_err(std::io::Error::other)?;
            app.manage(draft_commands::Drafts::new(drafts));
            app.manage(draft_commands::SessionDrafts::new(
                scribademon::drafts::MemoryDrafts::new(),
            ));
            let history = scribademon::history::HistoryStore::open(&path.join("history.sqlite"))
                .map_err(std::io::Error::other)?;
            app.manage(history_commands::History::new(history));

            let open = MenuItem::with_id(app, "open", "Открыть ScribaDemon", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().expect("Missing application icon").clone())
                .tooltip("ScribaDemon")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event {
                        show(tray.app_handle());
                    }
                })
                .build(app)?;
            if !hidden {
                show(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" { return; }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    window.state::<microphone::Recorder>().cancel_all();
                    if window.hide().is_ok() { api.prevent_close(); }
                }
                WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                    window.state::<microphone::Recorder>().cancel_all();
                    let _ = window.hide();
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("Failed to start ScribaDemon");
}
