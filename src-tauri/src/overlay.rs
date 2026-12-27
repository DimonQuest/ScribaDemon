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
        const NEAREST: u32 = 2;
        const NO_ACTIVATE: u32 = 0x10;
        const SHOW: u32 = 0x40;
        let mut target = MonitorFromPoint(Point::default(), NEAREST);
        let mut anchor = None;
        if !pinned && GetGUIThreadInfo(0, &mut info) != 0 {
            let focus = if info.handles[1] != 0 {
                info.handles[1]
            } else {
                info.handles[0]
            };
            if focus != 0 {
                target = MonitorFromWindow(focus, NEAREST);
            }
            if info.handles[5] != 0 {
                let mut pt = Point {
                    x: info.caret.right,
                    y: info.caret.bottom,
                };
                if ClientToScreen(info.handles[5], &mut pt) != 0 {
                    target = MonitorFromPoint(pt, NEAREST);
                    anchor = Some((pt.x + 12, pt.y + 10));
                }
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
            (320, 112)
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
