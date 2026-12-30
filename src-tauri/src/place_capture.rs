//! Best-effort capture of the in-window context (chat, browser tab or
//! document) through Windows UI Automation.
//!
//! Only element names and stable identifiers (AutomationId or HelpText) are
//! read. The text of the focused field, of web content and of message lists is
//! never read. Every failure returns [`Automation::Unavailable`] or
//! [`Automation::NoContext`], so the pure classifier in
//! `scribademon::place` can fall back to the window title heuristics or ask
//! the user to choose a draft manually.
//!
//! UI Automation is unverified against real Telegram/browser/editor builds;
//! see `docs/drafts.md` for the signal list and the limits.

use scribademon::place::{Ambiguity, Automation, Context, ContextKind};
use std::mem::ManuallyDrop;
use windows::core::{Interface, BSTR};
use windows::Win32::Foundation::{HWND, RPC_E_CHANGED_MODE, VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Variant::{VARIANT, VT_BOOL, VT_BSTR, VT_I4};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement,
    TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_DataItemControlTypeId,
    UIA_DocumentControlTypeId, UIA_ListItemControlTypeId, UIA_NamePropertyId,
    UIA_SelectionItemIsSelectedPropertyId, UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
    UIA_WindowControlTypeId, UIA_CONTROLTYPE_ID, UIA_PROPERTY_ID,
};

/// UI Automation calls are bounded so a hung target application cannot block
/// dictation; a short timeout turns into the ordinary fallback instead.
const TIMEOUT_MS: u32 = 150;
const MAX_ANCESTORS: usize = 32;

/// COM apartment guard: uninitialize only when this thread initialized COM.
struct Apartment(bool);

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn apartment() -> Option<Apartment> {
    let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if result.is_ok() {
        Some(Apartment(true))
    } else if result == RPC_E_CHANGED_MODE {
        // The thread is already initialized in another apartment; UI
        // Automation still works, but this call did not add a reference.
        Some(Apartment(false))
    } else {
        None
    }
}

/// Captures the in-window context of the focused control. `focus` and
/// `active` are the Win32 handles already validated by the caller; `process`
/// is their process id and is used to reject a focused element that changed
/// between the Win32 check and UI Automation.
pub fn automation(focus: usize, active: usize, process: u32) -> Automation {
    capture(
        HWND(focus as *mut core::ffi::c_void),
        HWND(active as *mut core::ffi::c_void),
        process,
    )
    .unwrap_or(Automation::Unavailable)
}

/// Whether the keyboard focus is a password field according to UI Automation.
/// `None` means UI Automation could not describe the focus (an unknown
/// control); callers decide how conservative to be.
pub fn focused_is_password() -> Option<bool> {
    let _apartment = apartment()?;
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
    if let Ok(automation2) = automation.cast::<IUIAutomation2>() {
        unsafe {
            let _ = automation2.SetConnectionTimeout(TIMEOUT_MS);
            let _ = automation2.SetTransactionTimeout(TIMEOUT_MS);
        }
    }
    let element = unsafe { automation.GetFocusedElement() }.ok()?;
    let value = unsafe { element.CurrentIsPassword() }.ok()?;
    Some(value.as_bool())
}

/// Bounding rectangle of the focused UI Automation element in physical screen
/// coordinates. Used to place the floating button near the focused field when
/// the control has no Win32 caret (browser editors, Electron applications).
pub fn focused_bounds() -> Option<(i32, i32, i32, i32)> {
    let _apartment = apartment()?;
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
    if let Ok(automation2) = automation.cast::<IUIAutomation2>() {
        unsafe {
            let _ = automation2.SetConnectionTimeout(TIMEOUT_MS);
            let _ = automation2.SetTransactionTimeout(TIMEOUT_MS);
        }
    }
    let element = unsafe { automation.GetFocusedElement() }.ok()?;
    let rect = unsafe { element.CurrentBoundingRectangle() }.ok()?;
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return None;
    }
    Some((rect.left, rect.top, rect.right, rect.bottom))
}

fn capture(focus: HWND, active: HWND, process: u32) -> Option<Automation> {
    let _apartment = apartment()?;
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
    if let Ok(automation2) = automation.cast::<IUIAutomation2>() {
        unsafe {
            let _ = automation2.SetConnectionTimeout(TIMEOUT_MS);
            let _ = automation2.SetTransactionTimeout(TIMEOUT_MS);
        }
    }
    let by_handle = || unsafe { automation.ElementFromHandle(focus) }.ok();
    // The actual keyboard focus can be deeper than the Win32 focus window
    // (web content, custom controls). Accept it only while it still belongs to
    // the validated process.
    let focus = match unsafe { automation.GetFocusedElement() } {
        Ok(element)
            if unsafe { element.CurrentProcessId() }.is_ok_and(|id| id == process as i32) =>
        {
            element
        }
        _ => by_handle()?,
    };
    let root = unsafe { automation.ElementFromHandle(active) }.ok()?;
    let walker = unsafe { automation.ControlViewWalker() }.ok()?;

    // Nearest element (the field itself or an ancestor) that names a chat or
    // tab. A Document is remembered but not returned yet: web chats and
    // browser tabs live inside a Document, and the selected chat/tab of the
    // window is a narrower context than the page itself.
    let mut current = focus;
    let mut document: Option<String> = None;
    for _ in 0..=MAX_ANCESTORS {
        let control_type = unsafe { current.CurrentControlType() }.ok()?;
        if control_type == UIA_WindowControlTypeId {
            break;
        }
        let kind = if control_type == UIA_TabItemControlTypeId {
            Some(ContextKind::Tab)
        } else if control_type == UIA_ListItemControlTypeId {
            Some(ContextKind::Chat)
        } else if control_type == UIA_DocumentControlTypeId {
            Some(ContextKind::Document)
        } else {
            None
        };
        if let Some(kind) = kind {
            if let Some(name) = element_name(&current) {
                if kind == ContextKind::Document {
                    // Documents often carry a generic name ("Text editor");
                    // the classifier prefers a distinguishing window title.
                    // Still verify the browser/multi-tab uniqueness through the
                    // selected tab, because a web page lives in a tab too.
                    document = Some(name);
                    break;
                }
                return Some(verify_unique(&automation, &root, &current, kind, &name));
            }
        }
        current = unsafe { walker.GetParentElement(&current) }.ok()?;
    }

    // Look for the selected tab or the selected chat/list item of the window
    // first; an in-page chat or browser tab inside a Document is this narrow
    // context. Only a genuinely document-level window falls back to the
    // Document name.
    match resolve_order(document, selected_context(&automation, &root)) {
        Resolved::Unavailable => Some(Automation::Unavailable),
        Resolved::None => Some(Automation::NoContext),
        Resolved::Selected(automation) => Some(automation),
        Resolved::Document(name) => Some(document_context(&automation, &root, &name)),
    }
}

/// Pure ordering of the two context sources: a selected chat/tab always beats
/// a Document ancestor, while a Document still beats "no context" and an
/// accessibility failure.
#[derive(Debug, PartialEq, Eq)]
enum Resolved {
    Unavailable,
    None,
    Selected(Automation),
    Document(String),
}

fn resolve_order(document: Option<String>, selected: Result<Option<Automation>, ()>) -> Resolved {
    match document {
        Some(name) => match selected {
            Ok(Some(automation)) => Resolved::Selected(automation),
            _ => Resolved::Document(name),
        },
        None => match selected {
            Err(()) => Resolved::Unavailable,
            Ok(Some(automation)) => Resolved::Selected(automation),
            Ok(None) => Resolved::None,
        },
    }
}

fn element_name(element: &IUIAutomationElement) -> Option<String> {
    let value = unsafe { element.CurrentName() }.ok()?;
    let value = value.to_string();
    let value = value.trim();
    (!value.is_empty()).then(|| value.chars().take(512).collect())
}

fn element_resource(element: &IUIAutomationElement) -> Option<String> {
    for value in [
        unsafe { element.CurrentAutomationId() }.ok(),
        unsafe { element.CurrentHelpText() }.ok(),
    ]
    .into_iter()
    .flatten()
    {
        let value: String = value.to_string().trim().chars().take(512).collect();
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

fn variant_i32(value: i32) -> VARIANT {
    let mut variant = VARIANT::default();
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = value;
    }
    variant
}

fn variant_bool(value: bool) -> VARIANT {
    let mut variant = VARIANT::default();
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_BOOL;
        inner.Anonymous.boolVal = if value { VARIANT_TRUE } else { VARIANT_FALSE };
    }
    variant
}

fn property_condition(
    automation: &IUIAutomation,
    property: UIA_PROPERTY_ID,
    value: &VARIANT,
) -> Option<IUIAutomationCondition> {
    unsafe { automation.CreatePropertyCondition(property, value) }.ok()
}

fn bstr_condition(
    automation: &IUIAutomation,
    property: UIA_PROPERTY_ID,
    value: &str,
) -> Option<IUIAutomationCondition> {
    let mut variant = VARIANT::default();
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_BSTR;
        inner.Anonymous.bstrVal = ManuallyDrop::new(BSTR::from(value));
    }
    let condition = unsafe { automation.CreatePropertyCondition(property, &variant) }.ok();
    // The condition owns its own copy; release the temporary string.
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        drop(ManuallyDrop::take(&mut inner.Anonymous.bstrVal));
    }
    condition
}

fn control_type_id(kind: ContextKind) -> UIA_CONTROLTYPE_ID {
    match kind {
        ContextKind::Tab => UIA_TabItemControlTypeId,
        ContextKind::Chat => UIA_ListItemControlTypeId,
        ContextKind::Document => UIA_DocumentControlTypeId,
        ContextKind::Other => UIA_ListItemControlTypeId,
    }
}

fn same_named(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    kind: ContextKind,
    name: &str,
) -> Option<Vec<IUIAutomationElement>> {
    let type_condition = property_condition(
        automation,
        UIA_ControlTypePropertyId,
        &variant_i32(control_type_id(kind).0),
    )?;
    let name_condition = bstr_condition(automation, UIA_NamePropertyId, name)?;
    let condition =
        unsafe { automation.CreateAndCondition(&type_condition, &name_condition) }.ok()?;
    let array = unsafe { root.FindAll(TreeScope_Descendants, &condition) }.ok()?;
    let length = unsafe { array.Length() }.ok()?;
    let mut elements = Vec::new();
    for index in 0..length {
        elements.push(unsafe { array.GetElement(index) }.ok()?);
    }
    Some(elements)
}

/// Two tabs or chats with the same visible name are ambiguous unless each has
/// a distinct stable identifier (for example an automation id or help text).
fn verify_unique(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    chosen: &IUIAutomationElement,
    kind: ContextKind,
    name: &str,
) -> Automation {
    let Some(matches) = same_named(automation, root, kind, name) else {
        return Automation::Unavailable;
    };
    if matches.len() <= 1 {
        return Automation::Found(Context {
            kind,
            title: name.to_string(),
            resource: None,
        });
    }
    let Some(chosen_resource) = element_resource(chosen) else {
        return Automation::Ambiguous(Ambiguity::Duplicate);
    };
    let mut resources: Vec<String> = Vec::with_capacity(matches.len());
    for element in &matches {
        let Some(resource) = element_resource(element) else {
            return Automation::Ambiguous(Ambiguity::Duplicate);
        };
        if resources.contains(&resource) {
            return Automation::Ambiguous(Ambiguity::Duplicate);
        }
        resources.push(resource);
    }
    Automation::Found(Context {
        kind,
        title: name.to_string(),
        resource: Some(chosen_resource),
    })
}

enum Selected {
    None,
    One(IUIAutomationElement, String),
    Many,
}

fn selected_of(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    control_type: UIA_CONTROLTYPE_ID,
) -> Result<Selected, ()> {
    let type_condition = property_condition(
        automation,
        UIA_ControlTypePropertyId,
        &variant_i32(control_type.0),
    )
    .ok_or(())?;
    let selected_condition = property_condition(
        automation,
        UIA_SelectionItemIsSelectedPropertyId,
        &variant_bool(true),
    )
    .ok_or(())?;
    let condition = unsafe { automation.CreateAndCondition(&type_condition, &selected_condition) }
        .map_err(|_| ())?;
    let array = unsafe { root.FindAll(TreeScope_Descendants, &condition) }.map_err(|_| ())?;
    let length = unsafe { array.Length() }.map_err(|_| ())?;
    let mut found: Option<(IUIAutomationElement, String)> = None;
    for index in 0..length {
        let element = unsafe { array.GetElement(index) }.map_err(|_| ())?;
        if let Some(name) = element_name(&element) {
            if found.is_some() {
                return Ok(Selected::Many);
            }
            found = Some((element, name));
        }
    }
    Ok(match found {
        Some((element, name)) => Selected::One(element, name),
        None => Selected::None,
    })
}

/// A document lives in a browser or editor tab. Verify the tab title so two
/// equal tab titles are reported as ambiguous; a unique tab keeps the document
/// name, which can be narrower (for example a web chat).
fn document_context(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    document_name: &str,
) -> Automation {
    let fallback = || {
        Automation::Found(Context {
            kind: ContextKind::Document,
            title: document_name.to_string(),
            resource: None,
        })
    };
    match selected_of(automation, root, UIA_TabItemControlTypeId) {
        Ok(Selected::Many) => Automation::Ambiguous(Ambiguity::Conflict),
        Ok(Selected::One(element, tab_name)) => {
            match verify_unique(automation, root, &element, ContextKind::Tab, &tab_name) {
                Automation::Found(context) => Automation::Found(Context {
                    kind: ContextKind::Document,
                    title: document_name.to_string(),
                    resource: context.resource,
                }),
                Automation::Ambiguous(reason) => Automation::Ambiguous(reason),
                // The duplicate check itself failed: keep the document name
                // instead of turning every accessible document into manual.
                _ => fallback(),
            }
        }
        _ => fallback(),
    }
}

fn selected_context(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
) -> Result<Option<Automation>, ()> {
    // Tabs first: browsers and tabbed editors. Chat lists are searched only
    // when the window has no selected tab.
    for (control_type, kind, verify) in [
        (UIA_TabItemControlTypeId, ContextKind::Tab, true),
        (UIA_ListItemControlTypeId, ContextKind::Chat, true),
        (UIA_TreeItemControlTypeId, ContextKind::Chat, false),
        (UIA_DataItemControlTypeId, ContextKind::Chat, false),
    ] {
        match selected_of(automation, root, control_type)? {
            Selected::Many => return Ok(Some(Automation::Ambiguous(Ambiguity::Conflict))),
            Selected::One(element, name) => {
                let result = if verify {
                    verify_unique(automation, root, &element, kind, &name)
                } else {
                    Automation::Found(Context {
                        kind,
                        title: name,
                        resource: None,
                    })
                };
                return Ok(Some(result));
            }
            Selected::None => {}
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::{resolve_order, Resolved};
    use scribademon::place::{Automation, Context, ContextKind};

    #[test]
    fn a_selected_chat_inside_a_document_beats_the_document() {
        let chat = Automation::Found(Context {
            kind: ContextKind::Chat,
            title: "Alice".into(),
            resource: None,
        });
        assert_eq!(
            resolve_order(Some("Messages".into()), Ok(Some(chat.clone()))),
            Resolved::Selected(chat)
        );
        // A plain document with no selected chat/tab still names the place.
        assert_eq!(
            resolve_order(Some("notes.txt".into()), Ok(None)),
            Resolved::Document("notes.txt".into())
        );
        assert_eq!(resolve_order(None, Ok(None)), Resolved::None);
        assert_eq!(resolve_order(None, Err(())), Resolved::Unavailable);
        // A failing lookup does not discard a known Document name.
        assert_eq!(
            resolve_order(Some("notes.txt".into()), Err(())),
            Resolved::Document("notes.txt".into())
        );
    }
}
