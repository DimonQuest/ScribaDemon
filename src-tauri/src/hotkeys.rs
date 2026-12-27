use scribademon::gesture::{Action, Gesture};
use std::{
    ptr::null_mut,
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, State};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, VK_ESCAPE, VK_F6, VK_LCONTROL, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RWIN, VK_SHIFT,
    },
    WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY},
};

struct Request {
    shortcut: String,
    hold: bool,
    events: Channel<String>,
    result: Sender<Result<(), &'static str>>,
}

pub struct Hotkeys(Sender<Request>);

impl Hotkeys {
    pub fn new() -> Self {
        let (send, receive) = mpsc::channel::<Request>();
        thread::spawn(move || {
            let origin = Instant::now();
            let mut active: Option<Request> = None;
            let mut gesture = Gesture::default();
            let mut registration = None;
            loop {
                let request =
                    match receive.recv_timeout(Duration::from_millis(if active.is_some() {
                        15
                    } else {
                        500
                    })) {
                        Ok(request) => Some(request),
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                    };
                if let Some(request) = request {
                    let next = match binding(&request.shortcut) {
                        Ok(next) => next,
                        Err(error) => {
                            let _ = request.result.send(Err(error));
                            continue;
                        }
                    };
                    if registration != next {
                        if let Some((flags, key)) = next {
                            // Reserve the new combination before releasing the working one.
                            if unsafe {
                                RegisterHotKey(
                                    null_mut(),
                                    hotkey_id(flags, key),
                                    flags | MOD_NOREPEAT,
                                    key,
                                )
                            } == 0
                            {
                                let _ = request.result.send(Err("conflict"));
                                continue;
                            }
                        }
                        if let Some((flags, key)) = registration {
                            unsafe {
                                UnregisterHotKey(null_mut(), hotkey_id(flags, key));
                            }
                        }
                        registration = next;
                    }
                    gesture = Gesture::default();
                    let _ = request.result.send(Ok(()));
                    active = (request.shortcut != "off").then_some(request);
                }
                let Some(config) = &active else {
                    continue;
                };
                if let Some((flags, key)) = registration {
                    let mut message = MSG::default();
                    while unsafe {
                        PeekMessageW(&mut message, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE)
                    } != 0
                    {
                        if message.wParam == hotkey_id(flags, key) as usize {
                            let _ = config.events.send("toggle".into());
                        }
                    }
                }
                // Read only shortcut state. Never intercept or suppress application input.
                let down = |key: u16| unsafe { GetAsyncKeyState(key.into()) < 0 };
                let right = down(VK_RCONTROL);
                let chord = right
                    && [
                        VK_LCONTROL,
                        VK_MENU,
                        VK_SHIFT,
                        VK_LWIN,
                        VK_RWIN,
                        b'C' as u16,
                        b'V' as u16,
                        b'X' as u16,
                        b'A' as u16,
                        b'Z' as u16,
                        b'Y' as u16,
                    ]
                    .into_iter()
                    .any(down);
                if let Some(action) = gesture.observe(
                    origin.elapsed().as_millis() as u64,
                    right,
                    chord,
                    down(VK_ESCAPE),
                    config.hold,
                ) {
                    let event = match action {
                        Action::Toggle if registration.is_some() => continue,
                        Action::Toggle => "toggle",
                        Action::Start => "start",
                        Action::Stop => "stop",
                        Action::Cancel => "cancel",
                    };
                    let _ = config.events.send(event.into());
                }
            }
        });
        Self(send)
    }
}

fn hotkey_id(flags: u32, key: u32) -> i32 {
    (flags * 256 + key) as i32
}

fn binding(shortcut: &str) -> Result<Option<(u32, u32)>, &'static str> {
    if matches!(shortcut, "off" | "right") {
        return Ok(None);
    }
    let (modifier, key) = shortcut.split_once('+').unwrap_or(("", shortcut));
    let flags = match modifier {
        "" => 0,
        "Ctrl" => MOD_CONTROL,
        "Alt" => MOD_ALT,
        "Shift" => MOD_SHIFT,
        _ => return Err("unsupported"),
    };
    let number = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (6..=11).contains(n))
        .ok_or("unsupported")?;
    Ok(Some((flags, u32::from(VK_F6) + number - 6)))
}

#[tauri::command]
pub fn configure_hotkeys(
    state: State<'_, Hotkeys>,
    shortcut: String,
    hold: bool,
    events: Channel<String>,
) -> Result<(), &'static str> {
    let (result, wait) = mpsc::channel();
    state
        .0
        .send(Request {
            shortcut,
            hold,
            events,
            result,
        })
        .map_err(|_| "worker")?;
    wait.recv().map_err(|_| "worker")?
}

#[tauri::command]
pub fn capture_indicator(app: tauri::AppHandle, live: bool) -> Result<(), &'static str> {
    let tray = app.tray_by_id("main").ok_or("tray")?;
    let icon = if live {
        let mut pixels = vec![0u8; 32 * 32 * 4];
        for y in 0i32..32 {
            for x in 0i32..32 {
                let r = (2 * x - 31).pow(2) + (2 * y - 31).pow(2);
                if r <= 900 {
                    let i = (y * 32 + x) as usize * 4;
                    pixels[i..i + 4].copy_from_slice(if r <= 625 {
                        &[220, 32, 60, 255]
                    } else {
                        &[255; 4]
                    });
                }
            }
        }
        Some(tauri::image::Image::new_owned(pixels, 32, 32))
    } else {
        app.default_window_icon().cloned()
    };
    tray.set_icon(icon).map_err(|_| "tray")?;
    tray.set_tooltip(Some(if live {
        "ScribaDemon · REC"
    } else {
        "ScribaDemon"
    }))
    .map_err(|_| "tray")
}
