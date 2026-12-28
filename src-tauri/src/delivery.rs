use scribademon::drafts::Binding;
use scribademon::insertion::{Destination, Editor, Field, Receipt};
use scribademon::place::Place;
use std::{collections::HashMap, sync::Mutex};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::{
        Controls::{EM_GETLIMITTEXT, EM_GETPASSWORDCHAR, EM_GETSEL, EM_REPLACESEL},
        WindowsAndMessaging::*,
    },
};

type Identity = (usize, usize, u32, u32);

fn window_text(hwnd: HWND) -> Option<String> {
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 || length > 4096 {
        return None;
    }
    let mut buffer = vec![0u16; length as usize + 1];
    let count = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    if count <= 0 {
        return None;
    }
    String::from_utf16(&buffer[..count as usize]).ok()
}

fn class_name(hwnd: HWND) -> Option<String> {
    let mut buffer = [0u16; 256];
    let count = unsafe { GetClassNameW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    (count > 0).then(|| String::from_utf16_lossy(&buffer[..count as usize]))
}

fn process_name(id: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    if handle.is_null() {
        return None;
    }
    let mut buffer = vec![0u16; 1024];
    let mut length = buffer.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length) };
    unsafe { CloseHandle(handle) };
    if ok == 0 || length == 0 {
        return None;
    }
    let path = String::from_utf16(&buffer[..length as usize]).ok()?;
    let name = path.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    (!name.is_empty()).then_some(name)
}

/// Application, window and control identity of an already validated focus.
/// Window handles are runtime-only, so they are deliberately not part of the
/// persisted place key.
fn place_of(id: &Identity) -> Option<Place> {
    let focus = id.0 as HWND;
    let active = id.1 as HWND;
    Place::new(
        process_name(id.3)?,
        class_name(active)?,
        window_text(active)?,
        class_name(focus)?,
        unsafe { GetDlgCtrlID(focus) },
    )
}

pub fn current_place() -> Option<String> {
    identity()
        .and_then(|id| place_of(&id))
        .map(|place| place.key())
}

#[tauri::command]
pub fn focused_place() -> Option<String> {
    current_place()
}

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
    place: Option<Place>,
    initial: std::thread::JoinHandle<Destination>,
}

impl Anchor {
    pub fn begin() -> Option<Self> {
        let id = identity()?;
        let place = place_of(&id);
        Some(Self {
            id,
            place,
            initial: std::thread::spawn(move || Destination::capture(&Native(Some(id)))),
        })
    }

    pub fn unchanged(&self) -> bool {
        identity() == Some(self.id)
    }

    pub fn place_key(&self) -> Option<String> {
        self.place.as_ref().map(Place::key)
    }

    pub fn label(&self) -> Option<String> {
        self.place.as_ref().map(Place::label)
    }
}

#[derive(Default)]
pub struct Delivery {
    session: Mutex<Option<(u32, Destination)>>,
    /// Last verified destination of a place draft, captured while the input
    /// place itself was focused. A later explicit insert may use it only after
    /// the target is verified again by `Native` and `Destination`.
    manual: Mutex<Option<(String, Destination)>>,
    /// Place bindings of normally stopped sessions whose result has not been
    /// delivered yet. A failed delivery finishes the rendered text into the
    /// original draft; a successful one drops the binding.
    bindings: Mutex<HashMap<u32, Binding>>,
}

impl Delivery {
    pub fn remember_binding(&self, id: u32, binding: Binding) {
        if let Ok(mut bindings) = self.bindings.lock() {
            bindings.insert(id, binding);
        }
    }

    fn take_binding(&self, id: u32) -> Option<Binding> {
        self.bindings.lock().ok()?.remove(&id)
    }

    pub fn ready(&self, id: u32, anchor: Option<Anchor>) {
        if let Ok(mut slot) = self.session.lock() {
            *slot = anchor
                .filter(|a| a.unchanged())
                .and_then(|a| a.initial.join().ok())
                .map(|destination| (id, destination));
        }
    }

    fn write(&self, id: u32, text: &str, confirm: bool) -> &'static str {
        let Ok(mut slot) = self.session.lock() else {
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
        if receipt == Receipt::Inserted {
            if let Ok(mut bindings) = self.bindings.lock() {
                bindings.remove(&id);
            }
        }
        match receipt {
            Receipt::Inserted => "inserted",
            Receipt::Manual => "manual",
            Receipt::Unknown => "unknown",
            Receipt::Confirm => "confirm",
        }
    }

    /// Remembers the current target of `place` while the place itself is
    /// focused, so «Insert» pressed in the application window can still be
    /// verified against that exact field after the user returns to it.
    pub fn prepare(&self, place: &str) -> bool {
        if current_place().as_deref() != Some(place) {
            return false;
        }
        let Some(anchor) = Anchor::begin() else {
            return false;
        };
        if anchor.place_key().as_deref() != Some(place) {
            return false;
        }
        let Ok(target) = anchor.initial.join() else {
            return false;
        };
        if current_place().as_deref() != Some(place) || !target.targeted() {
            return false;
        }
        let Ok(mut slot) = self.manual.lock() else {
            return false;
        };
        *slot = Some((place.to_owned(), target));
        true
    }

    /// Writes a place draft only into that exact input place. When the place
    /// is focused now the target is captured afresh; when the application
    /// window holds focus, a previously prepared target asks the user to
    /// return to the field (`confirm`) instead of inserting into the app.
    /// A missing or ambiguous target returns `manual` and never inserts.
    pub fn insert_now(&self, place: &str, text: &str, confirm: bool) -> &'static str {
        if !confirm {
            let same = current_place().as_deref() == Some(place);
            if same {
                let Some(anchor) = Anchor::begin() else {
                    return "manual";
                };
                if anchor.place_key().as_deref() != Some(place) {
                    return "manual";
                }
                let Ok(target) = anchor.initial.join() else {
                    return "unknown";
                };
                if current_place().as_deref() != Some(place) || !target.targeted() {
                    return "manual";
                }
                let Ok(mut slot) = self.manual.lock() else {
                    return "manual";
                };
                *slot = Some((place.to_owned(), target));
            } else {
                let Ok(slot) = self.manual.lock() else {
                    return "manual";
                };
                return match slot.as_ref() {
                    Some((pending, _)) if pending == place => "confirm",
                    _ => "manual",
                };
            }
        }
        let Ok(mut slot) = self.manual.lock() else {
            return "manual";
        };
        let Some((pending, target)) = slot.as_mut() else {
            return "manual";
        };
        if pending != place {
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
pub fn prepare_place_draft(delivery: tauri::State<'_, Delivery>, place: String) -> bool {
    delivery.prepare(&place)
}

#[tauri::command]
pub fn insert_place_draft(
    delivery: tauri::State<'_, Delivery>,
    place: String,
    text: String,
    confirm: bool,
) -> String {
    delivery.insert_now(&place, &text, confirm).to_string()
}

/// Finishes a rendered result that could not be delivered into the draft of
/// its original place. The binding taken at dictation start keeps the rules:
/// an edited or deleted draft is never overwritten or restored; the fragment
/// is preserved as a separate draft instead. Returns whether text was stored.
#[tauri::command]
pub fn hold_place_draft(
    app: tauri::AppHandle,
    id: u32,
    text: String,
) -> Result<bool, &'static str> {
    use tauri::Manager;
    let binding = app.state::<Delivery>().take_binding(id);
    let Some(binding) = binding else {
        return Ok(false);
    };
    if text.trim().is_empty() {
        return Ok(false);
    }
    let drafts = app.state::<crate::draft_commands::Drafts>();
    let memory = app.state::<crate::draft_commands::SessionDrafts>();
    let history = app.state::<crate::history_commands::History>();
    let incognito = crate::draft_commands::incognito(&history).unwrap_or(true);
    let saved = if binding.in_memory() {
        memory.lock().map_err(|_| "store")?.finish(&binding, &text)
    } else if incognito {
        let mut store = memory.lock().map_err(|_| "store")?;
        let fresh = store.bind_labeled(binding.place(), binding.label());
        store.finish(&fresh, &text)
    } else {
        drafts.lock().map_err(|_| "store")?.finish(
            &binding,
            &text,
            crate::draft_commands::now()?,
        )
    };
    match saved {
        Ok(_) => Ok(true),
        Err(_) => {
            let fallback = if binding.in_memory() || incognito {
                memory.lock().map_err(|_| "store")?.save(None, "", &text)
            } else {
                drafts.lock().map_err(|_| "store")?.save(
                    None,
                    "",
                    &text,
                    crate::draft_commands::now()?,
                )
            };
            Ok(fallback.is_ok())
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
