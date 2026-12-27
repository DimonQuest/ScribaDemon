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
    fn GetMonitorInfoW(monitor: isize, info: *mut Monitor) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: isize, mode: i32) -> i32;
    fn GetDpiForWindow(hwnd: isize) -> u32;
}

fn fit(work: Rect, anchor: Option<(i32, i32)>, w: i32, h: i32) -> (i32, i32) {
    let (x, y) = anchor.unwrap_or((work.right - w - 20, work.bottom - h - 20));
    (
        x.min(work.right - w).max(work.left),
        y.min(work.bottom - h).max(work.top),
    )
}

#[tauri::command]
pub fn place_overlay(app: AppHandle, view: String, pinned: bool) -> Result<(), String> {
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
        let mut pt = Point::default();
        let mut anchor = None;
        if !pinned && GetGUIThreadInfo(0, &mut info) != 0 && info.handles[5] != 0 {
            pt = Point {
                x: info.caret.right,
                y: info.caret.bottom,
            };
            if ClientToScreen(info.handles[5], &mut pt) != 0 {
                anchor = Some((pt.x + 12, pt.y + 10));
            }
        }
        let mut monitor = Monitor {
            size: std::mem::size_of::<Monitor>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromPoint(pt, 2), &mut monitor) == 0 {
            return Err("monitor".into());
        }
        let scale = GetDpiForWindow(hwnd).max(96) as i32;
        let (w, h) = if view == "panel" {
            (320, 112)
        } else {
            (48, 48)
        };
        let (w, h) = (w * scale / 96, h * scale / 96);
        let (x, y) = fit(monitor.work, anchor, w, h);
        if SetWindowPos(hwnd, -1, x, y, w, h, 0x10 | 0x40) == 0 {
            return Err("position".into());
        }
    }
    Ok(())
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
