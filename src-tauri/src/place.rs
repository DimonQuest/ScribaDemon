//! Identity of an input place. Ticket #14 distinguishes places at the
//! application, window and control level; ticket #15 refines the identity
//! inside one window (chat, browser tab, document) without changing the draft
//! store or the dictation coordinator.
//!
//! Capture (Windows UI Automation and window title heuristics) is kept out of
//! this module: callers pass the facts they managed to read into [`classify`],
//! so the fallback rules can be tested without a real browser or messenger.

use sha2::{Digest, Sha256};

/// Coarse identity of the field that was focused when dictation started.
///
/// The key is a hash so window titles and document names never reach the
/// plaintext part of the draft database. Missing or unreliable parts are
/// rejected by [`classify`] instead of guessing: the user then chooses a draft
/// manually.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    process: String,
    window_class: String,
    window_title: String,
    control_class: String,
    control_id: i32,
    context: Option<Context>,
}

impl Place {
    /// Test-only constructor for expected key comparisons; production places
    /// always come from [`classify`].
    #[cfg(test)]
    fn new(
        process: impl Into<String>,
        window_class: impl Into<String>,
        window_title: impl Into<String>,
        control_class: impl Into<String>,
        control_id: i32,
    ) -> Option<Self> {
        build(
            clean(process.into()),
            clean(window_class.into()),
            stable_title(&window_title.into()),
            clean(control_class.into()),
            control_id,
            None,
        )
    }

    /// Stable key stored with the draft. Length prefixes keep the parts
    /// unambiguous even when a title contains separators. A reliably
    /// identified in-window context replaces the volatile window title in the
    /// key, so unread counters and other title decorations cannot split one
    /// chat, tab or document into several places.
    pub fn key(&self) -> String {
        let mut hash = Sha256::new();
        hash.update((self.process.len() as u64).to_le_bytes());
        hash.update(self.process.as_bytes());
        hash.update((self.window_class.len() as u64).to_le_bytes());
        hash.update(self.window_class.as_bytes());
        match &self.context {
            None => {
                // Window-level formula from ticket #14, kept so existing
                // drafts of stable windows remain reachable.
                hash.update((self.window_title.len() as u64).to_le_bytes());
                hash.update(self.window_title.as_bytes());
                hash.update((self.control_class.len() as u64).to_le_bytes());
                hash.update(self.control_class.as_bytes());
                hash.update(self.control_id.to_le_bytes());
            }
            Some(context) => {
                hash.update((self.control_class.len() as u64).to_le_bytes());
                hash.update(self.control_class.as_bytes());
                hash.update(self.control_id.to_le_bytes());
                hash.update(b"context");
                hash.update((context.title.len() as u64).to_le_bytes());
                hash.update(context.title.as_bytes());
                match &context.resource {
                    Some(resource) => {
                        hash.update([1u8]);
                        hash.update((resource.len() as u64).to_le_bytes());
                        hash.update(resource.as_bytes());
                    }
                    None => hash.update([0u8]),
                }
            }
        }
        format!(
            "place:{}",
            hash.finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        )
    }

    /// Human-readable label shown in the drafts list. It is stored encrypted
    /// as the draft title, never in the plaintext place column.
    pub fn label(&self) -> String {
        let name = match &self.context {
            Some(context) => context.title.as_str(),
            None => self.window_title.as_str(),
        };
        format!("{} — {}", self.process, name)
            .chars()
            .take(200)
            .collect()
    }
}

fn build(
    process: String,
    window_class: String,
    window_title: String,
    control_class: String,
    control_id: i32,
    context: Option<Context>,
) -> Option<Place> {
    if process.is_empty()
        || window_class.is_empty()
        || control_class.is_empty()
        || (window_title.is_empty() && context.is_none())
    {
        return None;
    }
    Some(Place {
        process,
        window_class,
        window_title,
        control_class,
        control_id,
        context,
    })
}

/// Kind of the in-window context that separates places inside one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextKind {
    Chat,
    Tab,
    Document,
    Other,
}

/// Stable in-window context: a chat title, browser tab title or document name.
/// It is hashed into the place key; the title is never stored in clear text in
/// the plaintext `draft.place` column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    pub kind: ContextKind,
    pub title: String,
    /// Additional stable identifier (for example a URL or automation id) that
    /// separates equal visible titles. Hashed together with the title.
    pub resource: Option<String>,
}

/// Why UI Automation could not produce a single context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambiguity {
    /// Several tabs, chats or documents share the same visible name.
    Duplicate,
    /// Several different contexts surround the focused field.
    Conflict,
    /// The field or its window could not be inspected reliably.
    Unsupported,
}

/// Result of the platform capture for the focused field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Automation {
    /// UI Automation was unavailable or failed.
    #[default]
    Unavailable,
    /// UI Automation inspected the field and found no narrower context: the
    /// window itself is the place (for example a single-document editor).
    NoContext,
    /// UI Automation identified exactly one context around the field.
    Found(Context),
    /// UI Automation could not choose between contexts.
    Ambiguous(Ambiguity),
}

/// Facts captured from the focused field. Tests build them directly; the
/// Windows capture layer fills them from Win32 and UI Automation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Captured {
    pub process: String,
    pub window_class: String,
    pub window_title: String,
    pub control_class: String,
    pub control_id: i32,
    pub automation: Automation,
}

/// Why the place cannot be used automatically. Both cases open the manual
/// draft choice and forbid automatic insertion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManualReason {
    /// Process, window or control facts are missing.
    MissingParts,
    /// Several contexts are equally plausible (for example equal tab titles).
    Ambiguous,
    /// Only the app title is visible and UI Automation could not inspect the
    /// window, so chats/tabs/documents inside it cannot be separated safely.
    CaptureFailed,
}

/// Decision at the public seam between capture and the draft store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Place(Place),
    Manual(ManualReason),
}

/// Classifies captured facts into one place or an explicit manual choice.
///
/// Rules:
/// - process, window class and control class are always required;
/// - an ambiguous UI Automation result always asks for a manual choice;
/// - a unique UI Automation context is used when the window title alone is
///   not narrower (typically Telegram, whose title does not name the chat);
/// - a window title such as `Chat - Telegram` or `Inbox - Google Chrome`
///   provides the context through a stable, counter-free heuristic;
/// - an app-only title (`Telegram`) is a window-level place only when UI
///   Automation inspected the window and found no narrower context.
pub fn classify(captured: Captured) -> Decision {
    let process = clean(captured.process);
    let window_class = clean(captured.window_class);
    let control_class = clean(captured.control_class);
    if process.is_empty() || window_class.is_empty() || control_class.is_empty() {
        return Decision::Manual(ManualReason::MissingParts);
    }
    if matches!(captured.automation, Automation::Ambiguous(_)) {
        return Decision::Manual(ManualReason::Ambiguous);
    }
    let title = stable_title(&captured.window_title);
    let inspected = matches!(
        captured.automation,
        Automation::NoContext | Automation::Found(_)
    );
    let automation_context = match &captured.automation {
        Automation::Found(context) => normalize_context(context, &title, &process),
        _ => None,
    };
    let (title_context, app_only) = match parse_title(&title, &process) {
        ParsedTitle::Context(context) => (Some(context), false),
        ParsedTitle::AppOnly => (None, true),
        ParsedTitle::Empty => (None, false),
    };
    // A captured UI Automation context is more specific than the window title
    // and must win even without a resource: in-page chats in a browser keep a
    // generic window title such as "Telegram - Google Chrome", and letting the
    // title context win would merge every chat in that window. The one
    // exception is a generic Document name ("Text editor"), which UI Automation
    // reports for ordinary editors where the title names the real document.
    let context = match automation_context {
        Some(automation)
            if automation.kind == ContextKind::Document
                && title_context.is_some()
                && is_generic_document_name(&automation.title) =>
        {
            title_context
        }
        Some(automation) => Some(automation),
        None => title_context,
    };
    if let Some(context) = context {
        return match build(
            process,
            window_class,
            title,
            control_class,
            captured.control_id,
            Some(context),
        ) {
            Some(place) => Decision::Place(place),
            None => Decision::Manual(ManualReason::MissingParts),
        };
    }
    if title.is_empty() {
        return Decision::Manual(ManualReason::MissingParts);
    }
    if app_only {
        if !inspected {
            // Only the application name is visible and UI Automation could
            // not inspect the window: chats, tabs or documents inside it
            // cannot be separated safely.
            return Decision::Manual(ManualReason::CaptureFailed);
        }
        // UI Automation inspected the window and found no narrower context.
        return match build(
            process,
            window_class,
            title,
            control_class,
            captured.control_id,
            None,
        ) {
            Some(place) => Decision::Place(place),
            None => Decision::Manual(ManualReason::MissingParts),
        };
    }
    Decision::Manual(ManualReason::MissingParts)
}

enum ParsedTitle {
    Empty,
    AppOnly,
    Context(Context),
}

/// Splits a stable window title into a narrower context and the application
/// suffix (`Inbox - Google Chrome`) when the suffix names the process.
fn parse_title(title: &str, process: &str) -> ParsedTitle {
    if title.is_empty() {
        return ParsedTitle::Empty;
    }
    if is_app_label(title, process) {
        return ParsedTitle::AppOnly;
    }
    if let Some((prefix, suffix)) = split_app_suffix(title) {
        if app_matches(process, suffix) {
            let prefix = prefix.trim();
            if prefix.is_empty() {
                return ParsedTitle::AppOnly;
            }
            return ParsedTitle::Context(Context {
                kind: ContextKind::Other,
                title: prefix.to_string(),
                resource: None,
            });
        }
        // Apps such as Telegram put the application name first:
        // `Telegram — Alice`.
        if is_app_label(prefix.trim(), process) {
            let suffix = suffix.trim();
            if suffix.is_empty() {
                return ParsedTitle::AppOnly;
            }
            return ParsedTitle::Context(Context {
                kind: ContextKind::Other,
                title: suffix.to_string(),
                resource: None,
            });
        }
    }
    ParsedTitle::Context(Context {
        kind: ContextKind::Other,
        title: title.to_string(),
        resource: None,
    })
}

/// UI Automation names some document controls generically instead of using
/// the file or page name; such a name must not hide the window-title document.
/// Unnamed editor tabs (Windows 11 Notepad shows «Текст»/«Без имени») are
/// generic too: only the window title identifies such a document.
fn is_generic_document_name(name: &str) -> bool {
    matches!(
        name.trim().to_lowercase().as_str(),
        "document"
            | "text document"
            | "text editor"
            | "editor"
            | "page"
            | "web page"
            | "web document"
            | "untitled"
            | "text"
            | "документ"
            | "редактор текста"
            | "текст"
            | "без имени"
            | "новый документ"
    )
}

/// Removes the editor's modified/unsaved state from a tab or document name
/// (`chatgpt.txt. Не изменено.` → `chatgpt.txt`), so that editing a document
/// does not change its input place. Only a known state word after a separator
/// is removed; a name that is only a state word stays intact.
fn stable_context_name(raw: &str) -> String {
    const STATES: [&str; 4] = ["не изменено", "not modified", "изменено", "modified"];
    let cleaned = clean(raw.to_string());
    let trimmed = cleaned.trim_end_matches(['.', ' ']);
    let chars: Vec<char> = trimmed.chars().collect();
    let lower: Vec<char> = trimmed.chars().flat_map(|c| c.to_lowercase()).collect();
    for state in STATES {
        let suffix: Vec<char> = state.chars().collect();
        if lower.len() != chars.len() || chars.len() <= suffix.len() {
            continue;
        }
        if lower[chars.len() - suffix.len()..] != suffix[..] {
            continue;
        }
        let mut head: Vec<char> = chars[..chars.len() - suffix.len()].to_vec();
        while head.last().is_some_and(|c| c.is_whitespace()) {
            head.pop();
        }
        if !head
            .last()
            .is_some_and(|c| matches!(c, '.' | '—' | '–' | '|' | '·'))
        {
            continue;
        }
        while head.last().is_some_and(|c| {
            c.is_whitespace() || matches!(c, '.' | '—' | '–' | '|' | '·')
        }) {
            head.pop();
        }
        if head.iter().any(|c| !c.is_whitespace()) {
            return head.iter().collect::<String>().trim().to_string();
        }
    }
    cleaned
}

fn split_app_suffix(title: &str) -> Option<(&str, &str)> {
    let mut best: Option<(usize, usize)> = None;
    for separator in [" - ", " — ", " – ", " | "] {
        if let Some(index) = title.rfind(separator) {
            if best.is_none_or(|(current, _)| index > current) {
                best = Some((index, separator.len()));
            }
        }
    }
    best.map(|(index, length)| (&title[..index], &title[index + length..]))
}

fn process_stem(process: &str) -> String {
    process
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(process)
        .to_ascii_lowercase()
        .trim_end_matches(".exe")
        .to_string()
}

/// Application suffixes used by common Windows apps whose process name does
/// not literally appear in the title (for example `WINWORD.EXE` → `Word`).
fn app_aliases(stem: &str) -> &'static [&'static str] {
    match stem {
        "winword" => &["word"],
        "excel" => &["excel"],
        "powerpnt" => &["powerpoint"],
        "msedge" => &["microsoft edge", "edge"],
        "chrome" => &["google chrome", "chrome"],
        "firefox" => &["mozilla firefox", "firefox"],
        "notepad" => &["notepad"],
        "code" => &["visual studio code"],
        "explorer" => &["file explorer"],
        "telegram" => &["telegram"],
        "whatsapp" => &["whatsapp"],
        "slack" => &["slack"],
        "discord" => &["discord"],
        _ => &[],
    }
}

fn contains_label(text: &str, label: &str) -> bool {
    let padded = format!(" {} ", text.trim().to_lowercase());
    let label = label.trim().to_lowercase();
    !label.is_empty() && padded.contains(&format!(" {label} "))
}

fn is_app_label(title: &str, process: &str) -> bool {
    let title = title.trim().to_lowercase();
    let stem = process_stem(process);
    !title.is_empty()
        && (title == stem || title == format!("{stem}.exe")
            || app_aliases(&stem).iter().any(|alias| title == *alias))
}

fn app_matches(process: &str, suffix: &str) -> bool {
    let suffix = suffix.trim();
    let stem = process_stem(process);
    if suffix.is_empty() || stem.is_empty() {
        return false;
    }
    contains_label(suffix, &stem)
        || app_aliases(&stem)
            .iter()
            .any(|alias| contains_label(suffix, alias))
}

/// Drops UI Automation contexts that merely repeat the window title or the
/// application name: they do not narrow the place inside the window.
fn normalize_context(context: &Context, title: &str, process: &str) -> Option<Context> {
    // Unread counters in tab titles («(3) Telegram») are decorations like in
    // window titles; the editor's modified state is stripped afterwards.
    let name = stable_context_name(&stable_title(&clean(context.title.clone())));
    if name.is_empty() {
        return None;
    }
    let lower = name.to_lowercase();
    if is_app_label(&name, process) || lower == title.to_lowercase() {
        return None;
    }
    // An unnamed editor tab («Текст», «Без имени») does not distinguish one
    // document from another; the window title is the better identity and is
    // already normalized against unsaved markers.
    if matches!(context.kind, ContextKind::Tab | ContextKind::Document)
        && is_generic_document_name(&name)
    {
        return None;
    }
    let resource = context
        .resource
        .as_ref()
        .map(|value| clean(value.clone()))
        .filter(|value| !value.is_empty());
    Some(Context {
        kind: context.kind,
        title: name,
        resource,
    })
}

/// Removes volatile decorations from a window title: unread counters
/// (`(3)`, `[4]`), unsaved markers (`*`, `•`, `●`) and repeated spaces.
/// Counters are removed only at the edges and next to title separators, so a
/// year in `Project (2024)` is kept.
fn stable_title(raw: &str) -> String {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    let mut kept: Vec<String> = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.iter().enumerate() {
        if is_marker(token) || is_counter(token) && counter_is_decoration(&tokens, index) {
            continue;
        }
        // Bullet markers are sometimes glued to the first word (`●document`).
        // A star is trimmed only when it touches a word (an unsaved marker);
        // glob-like titles such as `*.txt - Notepad` keep their name.
        let mut value = token.trim_matches(|character| {
            matches!(character, '•' | '●' | '▪' | '■' | '·')
        });
        if index == 0 {
            if let Some(rest) = value.strip_prefix('*') {
                if rest.chars().next().is_some_and(char::is_alphanumeric) {
                    value = rest;
                }
            }
        }
        if index + 1 == tokens.len() {
            if let Some(rest) = value.strip_suffix('*') {
                if rest.chars().last().is_some_and(char::is_alphanumeric) {
                    value = rest;
                }
            }
        }
        if value.is_empty() {
            continue;
        }
        kept.push(value.to_string());
    }
    kept.join(" ")
}

fn is_marker(token: &str) -> bool {
    matches!(token, "*" | "•" | "●" | "▪" | "■" | "·")
}

fn is_separator(token: &str) -> bool {
    matches!(token, "-" | "—" | "–" | "|" | "·")
}

fn is_counter(token: &str) -> bool {
    let inner = token
        .strip_prefix('(')
        .and_then(|value| value.strip_suffix(')'))
        .or_else(|| {
            token
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
        });
    let Some(inner) = inner else {
        return false;
    };
    let digits = inner.strip_suffix('+').unwrap_or(inner);
    // Unread counters are small (`(3)`, `[12]`, `(99+)`), while a year inside
    // `Project (2024)` is four digits and stays part of the name.
    !digits.is_empty()
        && digits.chars().all(|character| character.is_ascii_digit())
        && (inner.ends_with('+') || digits.len() <= 3)
}

/// A counter is decoration when it touches a title edge or a separator; a
/// counter inside a real name (`Project (2024)`) stays part of the title.
fn counter_is_decoration(tokens: &[&str], index: usize) -> bool {
    let before = index.checked_sub(1).map(|i| tokens[i]);
    let after = tokens.get(index + 1).copied();
    before.is_none()
        || after.is_none()
        || before.is_some_and(is_separator)
        || after.is_some_and(is_separator)
}

fn clean(value: String) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        classify, Ambiguity, Automation, Captured, Context, ContextKind, Decision, ManualReason,
        Place,
    };

    fn place(process: &str, title: &str, control: &str) -> Place {
        Place::new(process, "WindowClass", title, control, 7).unwrap()
    }

    fn captured(title: &str) -> Captured {
        Captured {
            process: "telegram.exe".into(),
            window_class: "WindowClass".into(),
            window_title: title.into(),
            control_class: "Edit".into(),
            control_id: 7,
            automation: Automation::NoContext,
        }
    }

    fn for_process(process: &str, title: &str, automation: Automation) -> Captured {
        Captured {
            process: process.into(),
            window_class: "WindowClass".into(),
            window_title: title.into(),
            control_class: "Edit".into(),
            control_id: 7,
            automation,
        }
    }

    fn context(kind: ContextKind, title: &str, resource: Option<&str>) -> Automation {
        Automation::Found(Context {
            kind,
            title: title.into(),
            resource: resource.map(str::to_string),
        })
    }

    fn chat(title: &str) -> Automation {
        context(ContextKind::Chat, title, None)
    }

    fn key(title: &str) -> String {
        match classify(captured(title)) {
            Decision::Place(place) => place.key(),
            other => panic!("expected a reliably identified place, got {other:?}"),
        }
    }

    fn key_of(facts: Captured) -> String {
        match classify(facts) {
            Decision::Place(place) => place.key(),
            other => panic!("expected a reliably identified place, got {other:?}"),
        }
    }

    #[test]
    fn same_parts_produce_the_same_key_after_a_restart() {
        let first = place("telegram.exe", "Telegram", "Edit");
        let second = place("telegram.exe", "Telegram", "Edit");
        assert_eq!(first.key(), second.key());
        assert!(first.key().starts_with("place:"));
        assert_eq!(first.label(), "telegram.exe — Telegram");
    }

    #[test]
    fn different_apps_windows_or_controls_have_different_keys() {
        let base = place("telegram.exe", "Telegram", "Edit");
        assert_ne!(base.key(), place("browser.exe", "Telegram", "Edit").key());
        assert_ne!(base.key(), place("telegram.exe", "Other chat", "Edit").key());
        assert_ne!(base.key(), place("telegram.exe", "Telegram", "RichEdit").key());
        let other_id = Place::new("telegram.exe", "WindowClass", "Telegram", "Edit", 8).unwrap();
        assert_ne!(base.key(), other_id.key());
    }

    #[test]
    fn the_key_never_contains_the_window_title() {
        let key = place("browser.exe", "Private document name", "Edit").key();
        assert!(!key.contains("Private"));
        assert!(!key.contains("document"));
    }

    #[test]
    fn a_place_without_reliable_parts_is_ambiguous() {
        assert!(Place::new("", "WindowClass", "Telegram", "Edit", 1).is_none());
        assert!(Place::new("telegram.exe", "", "Telegram", "Edit", 1).is_none());
        assert!(Place::new("telegram.exe", "WindowClass", "  ", "Edit", 1).is_none());
        assert!(Place::new("telegram.exe", "WindowClass", "Telegram", "", 1).is_none());
    }

    #[test]
    fn a_plain_window_keeps_the_window_level_key() {
        let Decision::Place(place) = classify(captured("Telegram")) else {
            panic!("expected a reliably identified place");
        };
        assert_eq!(
            place.key(),
            Place::new("telegram.exe", "WindowClass", "Telegram", "Edit", 7)
                .unwrap()
                .key()
        );
        assert_eq!(place.label(), "telegram.exe — Telegram");
    }

    #[test]
    fn unread_counters_and_unsaved_markers_do_not_change_the_place() {
        assert_eq!(key("Telegram"), key("Telegram (3)"));
        assert_eq!(key("Telegram"), key("(12) Telegram"));
        assert_eq!(key("Telegram"), key("* Telegram"));
        assert_eq!(key("Telegram"), key("*Telegram"));
        assert_eq!(key("Telegram"), key("Telegram [4]"));
        assert_eq!(key("Telegram"), key("Telegram*"));
    }

    #[test]
    fn modified_state_in_a_tab_name_does_not_split_the_place() {
        // Named document: the tab keeps its name without the state suffix.
        let stored = for_process(
            "notepad.exe",
            "chatgpt.txt — Блокнот",
            context(ContextKind::Tab, "chatgpt.txt. Не изменено.", None),
        );
        let edited = for_process(
            "notepad.exe",
            "*chatgpt.txt — Блокнот",
            context(ContextKind::Tab, "chatgpt.txt. Изменено.", None),
        );
        let Decision::Place(first) = classify(stored) else {
            panic!("expected a named tab place");
        };
        let Decision::Place(second) = classify(edited) else {
            panic!("expected a named tab place");
        };
        assert_eq!(first.key(), second.key());
        assert_eq!(first.label(), "notepad.exe — chatgpt.txt");

        // Untitled placeholder tab: the window title names the document and is
        // itself stable across the unsaved marker.
        let untitled = for_process(
            "notepad.exe",
            "Без имени — Блокнот",
            context(ContextKind::Tab, "Текст. Не изменено.", None),
        );
        let untitled_edited = for_process(
            "notepad.exe",
            "*Без имени — Блокнот",
            context(ContextKind::Tab, "Текст. Изменено.", None),
        );
        let Decision::Place(first) = classify(untitled) else {
            panic!("expected a window-title place");
        };
        let Decision::Place(second) = classify(untitled_edited) else {
            panic!("expected a window-title place");
        };
        assert_eq!(first.key(), second.key());
    }

    #[test]
    fn a_document_really_named_modified_keeps_its_name() {
        assert_eq!(super::stable_context_name("Modified"), "Modified");
        assert_eq!(super::stable_context_name("my-modified"), "my-modified");
        assert_eq!(super::stable_context_name("notes.txt"), "notes.txt");
        assert_eq!(
            super::stable_context_name("notes.txt. Not modified."),
            "notes.txt"
        );
    }

    #[test]
    fn missing_window_or_control_data_requires_a_manual_choice() {
        for facts in [
            {
                let mut facts = captured("Telegram");
                facts.process.clear();
                facts
            },
            {
                let mut facts = captured("Telegram");
                facts.window_class.clear();
                facts
            },
            {
                let mut facts = captured("Telegram");
                facts.control_class.clear();
                facts
            },
            captured("   "),
        ] {
            assert_eq!(
                classify(facts),
                Decision::Manual(ManualReason::MissingParts)
            );
        }
    }

    #[test]
    fn chats_tabs_and_documents_inside_one_window_have_separate_keys() {
        // Chats in Telegram: the window title is only the app name, the chat
        // name comes from UI Automation.
        let alice = for_process("Telegram.exe", "Telegram", chat("Alice"));
        let bob = for_process("Telegram.exe", "Telegram", chat("Bob"));
        assert_ne!(key_of(alice.clone()), key_of(bob));
        let Decision::Place(alice_place) = classify(alice) else {
            panic!("expected a chat place");
        };
        assert_eq!(alice_place.label(), "Telegram.exe — Alice");

        // Browser tabs and documents: the window title names the active tab or
        // document, so the fallback works even when UI Automation is down.
        let tab = |title| {
            key_of(for_process(
                "chrome.exe",
                title,
                Automation::Unavailable,
            ))
        };
        assert_ne!(
            tab("Inbox - Google Chrome"),
            tab("Sent - Google Chrome")
        );
        let document = |title| {
            key_of(for_process(
                "notepad.exe",
                title,
                Automation::NoContext,
            ))
        };
        assert_ne!(
            document("notes.txt - Notepad"),
            document("report.docx - Notepad")
        );
        let Decision::Place(document) = classify(for_process(
            "notepad.exe",
            "notes.txt - Notepad",
            Automation::NoContext,
        )) else {
            panic!("expected a document place");
        };
        assert_eq!(document.label(), "notepad.exe — notes.txt");

        // Chats whose title contains the chat name work without UI Automation.
        let chat_window = |title| {
            key_of(for_process(
                "Telegram.exe",
                title,
                Automation::Unavailable,
            ))
        };
        assert_ne!(
            chat_window("Alice - Telegram"),
            chat_window("Bob - Telegram")
        );
    }

    #[test]
    fn equal_visible_titles_or_conflicts_require_a_manual_choice() {
        for reason in [Ambiguity::Duplicate, Ambiguity::Conflict, Ambiguity::Unsupported] {
            let mut facts = for_process(
                "chrome.exe",
                "Telegram - Google Chrome",
                Automation::Ambiguous(reason),
            );
            facts.control_id = 7;
            assert_eq!(classify(facts), Decision::Manual(ManualReason::Ambiguous));
        }
        // A stable resource separates otherwise equal tab titles.
        let first = for_process(
            "chrome.exe",
            "Telegram - Google Chrome",
            context(ContextKind::Tab, "Telegram", Some("https://one.example")),
        );
        let second = for_process(
            "chrome.exe",
            "Telegram - Google Chrome",
            context(ContextKind::Tab, "Telegram", Some("https://two.example")),
        );
        assert_ne!(key_of(first), key_of(second));
    }

    #[test]
    fn a_failed_capture_with_only_an_app_title_requires_a_manual_choice() {
        assert_eq!(
            classify(for_process("Telegram.exe", "Telegram", Automation::Unavailable)),
            Decision::Manual(ManualReason::CaptureFailed)
        );
        assert_eq!(
            classify(for_process(
                "Telegram.exe",
                "Telegram (4)",
                Automation::Unavailable
            )),
            Decision::Manual(ManualReason::CaptureFailed)
        );
        // Captured with a distinguishing title, the title heuristic still works.
        assert!(matches!(
            classify(for_process(
                "Telegram.exe",
                "Alice - Telegram",
                Automation::Unavailable
            )),
            Decision::Place(_)
        ));
    }

    #[test]
    fn a_window_title_alone_can_identify_a_context() {
        let title_place = |process, title| {
            key_of(for_process(process, title, Automation::NoContext))
        };
        assert_ne!(
            title_place("chrome.exe", "Inbox - Google Chrome"),
            title_place("chrome.exe", "Inbox - Gmail")
        );
        let Decision::Place(place) = classify(for_process(
            "chrome.exe",
            "Inbox (3) - Gmail",
            Automation::NoContext,
        )) else {
            panic!("expected a tab place");
        };
        assert_eq!(place.label(), "chrome.exe — Inbox - Gmail");
    }

    #[test]
    fn title_churn_never_splits_a_context_place() {
        let mut facts = for_process(
            "Telegram.exe",
            "(3) Telegram — Alice",
            chat("Alice"),
        );
        let first = key_of(facts.clone());
        facts.window_title = "(4) Telegram — Alice".into();
        assert_eq!(key_of(facts.clone()), first);
        facts.window_title = "Telegram".into();
        assert_eq!(key_of(facts.clone()), first);
        facts.window_title = "* Telegram — Alice".into();
        assert_eq!(key_of(facts), first);

        // Counter churn in a title-derived context.
        let mail = |title| {
            key_of(for_process(
                "chrome.exe",
                title,
                Automation::Unavailable,
            ))
        };
        assert_eq!(mail("Inbox (3) - Gmail"), mail("Inbox (4) - Gmail"));
        assert_eq!(mail("Inbox (999+) - Gmail"), mail("Inbox - Gmail"));
        // A year in a real name is not an unread counter.
        assert_ne!(
            key_of(for_process(
                "notepad.exe",
                "Project (2024) - Notepad",
                Automation::NoContext
            )),
            key_of(for_process(
                "notepad.exe",
                "Project (2025) - Notepad",
                Automation::NoContext
            ))
        );
        // A star inside a file name is not an unsaved marker.
        let document = |title| {
            key_of(for_process("notepad.exe", title, Automation::NoContext))
        };
        assert_ne!(document("*.txt - Notepad"), document(".txt - Notepad"));
    }

    #[test]
    fn a_missing_window_title_is_acceptable_only_with_a_captured_context() {
        let mut facts = captured("");
        facts.automation = chat("Alice");
        assert!(matches!(classify(facts), Decision::Place(_)));

        let mut facts = captured("");
        facts.automation = Automation::NoContext;
        assert_eq!(classify(facts), Decision::Manual(ManualReason::MissingParts));
    }

    #[test]
    fn a_context_equal_to_the_window_title_adds_no_narrower_place() {
        // UI Automation reporting the same text as the window title is not a
        // narrower context; the stable window-level place is kept instead of
        // inventing a second key or asking for manual choice.
        let automation = context(ContextKind::Tab, "Telegram", None);
        let place = classify(for_process("Telegram.exe", "Telegram", automation));
        let Decision::Place(place) = place else {
            panic!("expected a window-level place");
        };
        assert_eq!(
            place.key(),
            Place::new("Telegram.exe", "WindowClass", "Telegram", "Edit", 7)
                .unwrap()
                .key()
        );
    }

    #[test]
    fn a_generic_document_name_does_not_hide_the_document_from_the_title() {
        let generic = context(ContextKind::Document, "Text editor", None);
        let facts = for_process("notepad.exe", "notes.txt - Notepad", generic);
        let Decision::Place(place) = classify(facts) else {
            panic!("expected a document place");
        };
        assert_eq!(place.label(), "notepad.exe — notes.txt");
        assert_eq!(
            place.key(),
            key_of(for_process(
                "notepad.exe",
                "notes.txt - Notepad",
                Automation::NoContext
            ))
        );
    }

    #[test]
    fn ui_automation_context_and_title_fallback_produce_the_same_place() {
        // Telegram's chat is named by UI Automation while the window title is
        // the app name; when UI Automation is down, a title that names the
        // chat still restores the same draft.
        let automated = key_of(for_process("Telegram.exe", "Telegram", chat("Alice")));
        let by_title = key_of(for_process(
            "Telegram.exe",
            "Telegram — Alice",
            Automation::Unavailable,
        ));
        assert_eq!(automated, by_title);
    }

    #[test]
    fn a_captured_chat_wins_over_a_browser_window_title() {
        // A web chat lives inside a browser whose title only names the site
        // ("Telegram - Google Chrome"). The UI Automation chat context has no
        // resource, yet it must separate Alice from Bob instead of letting
        // both fall back to the same title context.
        let alice = for_process(
            "chrome.exe",
            "Telegram - Google Chrome",
            chat("Alice"),
        );
        let bob = for_process("chrome.exe", "Telegram - Google Chrome", chat("Bob"));
        assert_ne!(key_of(alice.clone()), key_of(bob));
        let Decision::Place(place) = classify(alice) else {
            panic!("expected a chat place");
        };
        assert_eq!(place.label(), "chrome.exe — Alice");

        // A tab title reported by UI Automation likewise wins over the window
        // title when it is not the generic title-derived name.
        let first = for_process(
            "chrome.exe",
            "Telegram - Google Chrome",
            context(ContextKind::Tab, "Alice", None),
        );
        let second = for_process(
            "chrome.exe",
            "Telegram - Google Chrome",
            context(ContextKind::Tab, "Bob", None),
        );
        assert_ne!(key_of(first), key_of(second));
    }
}
