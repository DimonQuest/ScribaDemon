//! Native folder picker for choosing a speech model folder.

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS,
    BROWSEINFOW,
};

/// Opens the standard Windows folder picker owned by the main window. The
/// dialog runs on a blocking thread with its own message loop; the result is
/// the selected absolute path or `None` when the user cancels.
#[tauri::command]
pub async fn browse_folder(app: tauri::AppHandle, title: Option<String>) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || pick(&app, title))
        .await
        .ok()
        .flatten()
}

fn pick(app: &tauri::AppHandle, title: Option<String>) -> Option<String> {
    use tauri::Manager;
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map(|handle| HWND(handle.0))
        .unwrap_or_default();
    let label = title.unwrap_or_else(|| "Выберите папку модели".to_owned());
    let title: Vec<u16> = label.encode_utf16().chain([0]).collect();
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let owned = initialized.is_ok();
        let mut display = [0u16; 260];
        let info = BROWSEINFOW {
            hwndOwner: owner,
            pidlRoot: std::ptr::null_mut(),
            pszDisplayName: PWSTR(display.as_mut_ptr()),
            lpszTitle: PCWSTR(title.as_ptr()),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            lpfn: None,
            lParam: LPARAM(0),
            iImage: 0,
        };
        let pidl = SHBrowseForFolderW(&info);
        let mut path = [0u16; 260];
        let chosen = if pidl.is_null() {
            false
        } else {
            let ok = SHGetPathFromIDListW(pidl, &mut path);
            CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
            ok.as_bool()
        };
        if owned {
            CoUninitialize();
        }
        if !chosen {
            return None;
        }
        let length = path.iter().position(|&value| value == 0).unwrap_or(path.len());
        let selected = String::from_utf16_lossy(&path[..length]);
        (!selected.is_empty()).then_some(selected)
    }
}
