use tauri::{AppHandle, Manager};

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
#[derive(Default)]
struct ThreadInfo {
    size: u32,
    flags: u32,
    handles: [isize; 6],
    caret: Rect,
}
#[repr(C)]
#[derive(Default)]
struct Monitor {
    size: u32,
    bounds: Rect,
    work: Rect,
    flags: u32,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn GetGUIThreadInfo(id: u32, info: *mut ThreadInfo) -> i32;
    fn ClientToScreen(hwnd: isize, point: *mut Point) -> i32;
    fn MonitorFromPoint(point: Point, flags: u32) -> isize;
    fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut Monitor) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: isize, mode: i32) -> i32;
    fn GetDpiForWindow(hwnd: isize) -> u32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetWindowThreadProcessId(hwnd: isize, process: *mut u32) -> u32;
}

fn fit(work: Rect, anchor: Option<(i32, i32)>, w: i32, h: i32) -> (i32, i32) {
    let (x, y) = anchor.unwrap_or((work.right - w - 20, work.bottom - h - 20));
    (
        x.min(work.right - w).max(work.left),
        y.min(work.bottom - h).max(work.top),
    )
}

fn layout(
    work: Rect,
    anchor: Option<(i32, i32)>,
    size: (i32, i32),
    dpi: u32,
) -> (i32, i32, i32, i32) {
    let scale = i64::from(if dpi == 0 { 96 } else { dpi });
    let width = (i64::from(size.0) * scale / 96).min(i64::from(work.right - work.left)) as i32;
    let height = (i64::from(size.1) * scale / 96).min(i64::from(work.bottom - work.top)) as i32;
    let (x, y) = fit(work, anchor, width, height);
    (x, y, width, height)
}

#[tauri::command]
pub async fn place_overlay(
    app: AppHandle,
    view: String,
    pinned: bool,
    x: Option<i32>,
    y: Option<i32>,
) -> Result<(), String> {
    // Positioning may ask UI Automation for the focused field rectangle when
    // the control has no Win32 caret; keep that work off the main thread.
    tauri::async_runtime::spawn_blocking(move || place(app, view, pinned, x, y))
        .await
        .map_err(|_| "position".to_string())?
}

fn place(
    app: AppHandle,
    view: String,
    pinned: bool,
    x: Option<i32>,
    y: Option<i32>,
) -> Result<(), String> {
    let overlay = app.get_webview_window("overlay").ok_or("overlay")?;
    let hwnd = overlay.hwnd().map_err(|e| e.to_string())?.0 as isize;
    // The overlay is non-focusable at creation. SWP_NOACTIVATE also prevents
    // activation when changing size and visibility on another monitor.
    unsafe {
        if view == "hidden" {
            ShowWindow(hwnd, 0);
            return Ok(());
        }
        let mut info = ThreadInfo {
            size: std::mem::size_of::<ThreadInfo>() as u32,
            ..Default::default()
        };
        const NEAREST: u32 = 2;
        const NO_ACTIVATE: u32 = 0x10;
        const SHOW: u32 = 0x40;
        let mut target = MonitorFromPoint(Point::default(), NEAREST);
        let mut anchor = None;
        if pinned {
            // A pinned overlay stays where the user dragged it (or at the
            // default corner when no position is known yet).
            if let (Some(px), Some(py)) = (x, y) {
                target = MonitorFromPoint(Point { x: px, y: py }, NEAREST);
                anchor = Some((px, py));
            }
        } else if GetGUIThreadInfo(0, &mut info) != 0 {
            let focus = if info.handles[1] != 0 {
                info.handles[1]
            } else {
                info.handles[0]
            };
            if focus != 0 {
                target = MonitorFromWindow(focus, NEAREST);
            }
            let mut caret_point = None;
            if info.handles[5] != 0 {
                let mut pt = Point {
                    x: info.caret.right,
                    y: info.caret.bottom,
                };
                if ClientToScreen(info.handles[5], &mut pt) != 0 {
                    caret_point = Some((pt.x, pt.y));
                }
            }
            // Browsers and Electron applications expose no Win32 caret or an
            // unreliable one (outside the focused field), so the overlay used
            // to fall back to the monitor corner. Ask UI Automation for the
            // focused field rectangle and use it when the caret is missing or
            // outside that field; Notepad and other Win32 edits keep the exact
            // caret position.
            let mut active_process = 0u32;
            if info.handles[0] != 0 {
                GetWindowThreadProcessId(info.handles[0], &mut active_process);
            }
            let bounds = if active_process != 0 && active_process != std::process::id() {
                crate::place_capture::focused_bounds()
            } else {
                None
            };
            let careful = match (caret_point, bounds) {
                (Some((cx, cy)), Some((left, top, right, bottom))) => {
                    let inside = cx >= left - 4
                        && cx <= right + 4
                        && cy >= top - 4
                        && cy <= bottom + 4;
                    if inside {
                        Some((cx + 12, cy + 10))
                    } else {
                        Some((left, bottom.saturating_add(10)))
                    }
                }
                (Some((cx, cy)), None) => Some((cx + 12, cy + 10)),
                (None, Some((left, _top, _right, bottom))) => {
                    Some((left, bottom.saturating_add(10)))
                }
                (None, None) => None,
            };
            if let Some((px, py)) = careful {
                target = MonitorFromPoint(Point { x: px, y: py }, NEAREST);
                anchor = Some((px, py));
            }
        }
        let mut monitor = Monitor {
            size: std::mem::size_of::<Monitor>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(target, &mut monitor) == 0 {
            return Err("monitor".into());
        }
        if MonitorFromWindow(hwnd, NEAREST) != target
            && SetWindowPos(
                hwnd,
                -1,
                monitor.work.left,
                monitor.work.top,
                1,
                1,
                NO_ACTIVATE,
            ) == 0
        {
            return Err("position".into());
        }
        let size = if view == "panel" {
            (320, 132)
        } else {
            (48, 48)
        };
        let (x, y, w, h) = layout(monitor.work, anchor, size, GetDpiForWindow(hwnd));
        if SetWindowPos(hwnd, -1, x, y, w, h, NO_ACTIVATE | SHOW) == 0 {
            return Err("position".into());
        }
    }
    Ok(())
}

/// Current top-left corner of the overlay window, used when the text panel is
/// pinned in place with its header switch.
#[tauri::command]
pub fn overlay_position(app: AppHandle) -> Option<(i32, i32)> {
    let overlay = app.get_webview_window("overlay")?;
    let hwnd = overlay.hwnd().ok()?.0 as isize;
    unsafe {
        let mut rect = Rect::default();
        (GetWindowRect(hwnd, &mut rect) != 0).then_some((rect.left, rect.top))
    }
}

const VK_LBUTTON: i32 = 0x01;

/// Follows the mouse while the left button is held, moving the overlay window
/// with the cursor. The frontend starts the drag once the pointer has moved a
/// few pixels, so a plain click on the microphone button does not pin it.
/// Returns the final top-left corner and whether the window actually moved.
#[tauri::command]
pub async fn overlay_drag(app: AppHandle) -> Result<(i32, i32, bool), String> {
    tauri::async_runtime::spawn_blocking(move || drag(&app))
        .await
        .map_err(|_| "drag".to_string())?
}

fn drag(app: &AppHandle) -> Result<(i32, i32, bool), String> {
    let overlay = app.get_webview_window("overlay").ok_or("overlay")?;
    let hwnd = overlay.hwnd().map_err(|e| e.to_string())?.0 as isize;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    unsafe {
        let mut cursor = Point::default();
        let mut rect = Rect::default();
        if GetCursorPos(&mut cursor) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return Err("drag".into());
        }
        let start = (rect.left, rect.top);
        let offset = (cursor.x - rect.left, cursor.y - rect.top);
        loop {
            if GetAsyncKeyState(VK_LBUTTON) >= 0 {
                break;
            }
            if GetCursorPos(&mut cursor) != 0 {
                SetWindowPos(
                    hwnd,
                    0,
                    cursor.x - offset.0,
                    cursor.y - offset.1,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        let mut fin = Rect::default();
        if GetWindowRect(hwnd, &mut fin) == 0 {
            return Err("drag".into());
        }
        let moved = fin.left != start.0 || fin.top != start.1;
        Ok((fin.left, fin.top, moved))
    }
}

#[test]
fn fallback_and_edges_stay_inside_work_area() {
    let work = Rect {
        left: -1600,
        top: 0,
        right: 0,
        bottom: 900,
    };
    assert_eq!(fit(work, None, 320, 112), (-340, 768));
    assert_eq!(fit(work, Some((-10, 890)), 320, 112), (-320, 788));
}

#[test]
fn layout_scales_for_the_target_monitor_and_fits_its_work_area() {
    let work = Rect {
        left: -1920,
        top: 50,
        right: 0,
        bottom: 1080,
    };
    assert_eq!(
        layout(work, Some((-15, 1070)), (320, 112), 144),
        (-480, 912, 480, 168)
    );
    let narrow = Rect {
        left: 0,
        top: 0,
        right: 280,
        bottom: 150,
    };
    assert_eq!(layout(narrow, None, (320, 112), 192), (0, 0, 280, 150));
}
