use scribademon::insertion::{Destination, Editor, Field, Receipt};
use std::sync::Mutex;

use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Controls::{EM_GETLIMITTEXT, EM_GETPASSWORDCHAR, EM_GETSEL, EM_REPLACESEL},
        WindowsAndMessaging::*,
    },
};

type Identity = (usize, usize, u32, u32);

fn identity() -> Option<Identity> {
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let mut process = 0;
    // Query the foreground thread only, without attaching to its input queue.
    unsafe {
        if GetGUIThreadInfo(0, &mut info) == 0
            || info.hwndFocus.is_null()
            || info.hwndActive.is_null()
            || info.hwndActive != GetForegroundWindow()
            || GetAncestor(info.hwndFocus, GA_ROOT) != info.hwndActive
        {
            return None;
        }
        let thread = GetWindowThreadProcessId(info.hwndFocus, &mut process);
        if thread == 0 || process == 0 || process == std::process::id() {
            return None;
        }
        Some((
            info.hwndFocus as usize,
            info.hwndActive as usize,
            thread,
            process,
        ))
    }
}

fn message(hwnd: HWND, code: u32, w: usize, l: isize) -> Option<usize> {
    let mut result = 0;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            code,
            w,
            l,
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            100,
            &mut result,
        )
    };
    (ok != 0).then_some(result)
}

struct Native(Option<Identity>);
impl Editor for Native {
    fn focused(&self) -> Option<Field> {
        let id = identity()?;
        if self.0.is_some_and(|expected| id != expected) {
            return None;
        }
        let hwnd = id.0 as HWND;
        let mut class = [0u16; 64];
        let style = unsafe {
            let count = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            if count != 4
                || !class[..4].iter().copied().eq("Edit".encode_utf16())
                || IsWindowVisible(hwnd) == 0
                || IsWindowUnicode(hwnd) == 0
            {
                return None;
            }
            GetWindowLongW(hwnd, GWL_STYLE)
        };
        if style == 0
            || style & (ES_READONLY | ES_PASSWORD | ES_NUMBER | WS_DISABLED as i32) != 0
            || message(hwnd, EM_GETPASSWORDCHAR, 0, 0)? != 0
        {
            return None;
        }
        // Do not request existing text, selected text or clipboard contents.
        let length = message(hwnd, WM_GETTEXTLENGTH, 0, 0)?;
        let limit = message(hwnd, EM_GETLIMITTEXT, 0, 0)?.min(65534);
        let range = message(hwnd, EM_GETSEL, 0, 0)?;
        if range >= u32::MAX as usize || length > limit || identity()? != id {
            return None;
        }
        Some(Field {
            identity: id,
            selection: (range & 0xffff, range >> 16),
            length,
            limit,
            protected: false,
        })
    }

    fn replace(&mut self, field: Field, text: &str) -> bool {
        let encoded: Vec<_> = text.encode_utf16().chain([0]).collect();
        let hwnd = field.identity.0 as HWND;
        // The check and the write address the exact same control. Never send
        // keystrokes or search for a different recipient after a timeout.
        if self.focused() != Some(field)
            || message(hwnd, EM_REPLACESEL, 1, encoded.as_ptr() as isize).is_none()
        {
            return false;
        }
        let end = field.selection.0 + encoded.len() - 1;
        self.focused().is_some_and(|after| {
            after.identity == field.identity
                && after.selection == (end, end)
                && after.length == field.length - field.selection.1 + end
        })
    }
}

pub struct Anchor {
    id: Identity,
    initial: std::thread::JoinHandle<Destination>,
}

impl Anchor {
    pub fn begin() -> Option<Self> {
        let id = identity()?;
        Some(Self {
            id,
            initial: std::thread::spawn(move || Destination::capture(&Native(Some(id)))),
        })
    }

    pub fn unchanged(&self) -> bool {
        identity() == Some(self.id)
    }
}

#[derive(Default)]
pub struct Delivery(Mutex<Option<(u32, Destination)>>);

impl Delivery {
    pub fn ready(&self, id: u32, anchor: Option<Anchor>) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = anchor
                .filter(|a| a.unchanged())
                .and_then(|a| a.initial.join().ok())
                .map(|destination| (id, destination));
        }
    }

    fn write(&self, id: u32, text: &str, confirm: bool) -> &'static str {
        let Ok(mut slot) = self.0.lock() else {
            return "manual";
        };
        let Some((session, target)) = slot.as_mut() else {
            return "manual";
        };
        if *session != id {
            return "manual";
        }
        let receipt = target.write(&mut Native(None), text, confirm);
        if receipt != Receipt::Confirm {
            *slot = None;
        }
        match receipt {
            Receipt::Inserted => "inserted",
            Receipt::Manual => "manual",
            Receipt::Unknown => "unknown",
            Receipt::Confirm => "confirm",
        }
    }
}

#[tauri::command]
pub async fn deliver_capture(
    app: tauri::AppHandle,
    id: u32,
    text: String,
    confirm: bool,
) -> String {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Delivery>().write(id, &text, confirm))
        .await
        .unwrap_or("unknown")
        .to_string()
}
