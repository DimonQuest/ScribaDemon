//! Identity of an input place. Ticket #14 distinguishes places at the
//! application, window and control level; ticket #15 can refine these parts
//! (for example with a per-tab or per-chat identity) without changing the
//! draft store or the dictation coordinator.

use sha2::{Digest, Sha256};

/// Coarse identity of the field that was focused when dictation started.
///
/// The key is a hash so window titles and document names never reach the
/// plaintext part of the draft database. Missing or unreliable parts reject
/// the place instead of guessing: the user then chooses a draft manually.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    process: String,
    window_class: String,
    window_title: String,
    control_class: String,
    control_id: i32,
}

impl Place {
    pub fn new(
        process: impl Into<String>,
        window_class: impl Into<String>,
        window_title: impl Into<String>,
        control_class: impl Into<String>,
        control_id: i32,
    ) -> Option<Self> {
        let process = clean(process.into());
        let window_class = clean(window_class.into());
        let window_title = clean(window_title.into());
        let control_class = clean(control_class.into());
        if process.is_empty()
            || window_class.is_empty()
            || window_title.is_empty()
            || control_class.is_empty()
        {
            return None;
        }
        Some(Self {
            process,
            window_class,
            window_title,
            control_class,
            control_id,
        })
    }

    /// Stable key stored with the draft. Length prefixes keep the parts
    /// unambiguous even when a title contains separators.
    pub fn key(&self) -> String {
        let mut hash = Sha256::new();
        for part in [
            &self.process,
            &self.window_class,
            &self.window_title,
            &self.control_class,
        ] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part.as_bytes());
        }
        hash.update(self.control_id.to_le_bytes());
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
        format!("{} — {}", self.process, self.window_title)
            .chars()
            .take(200)
            .collect()
    }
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
    use super::Place;

    fn place(process: &str, title: &str, control: &str) -> Place {
        Place::new(process, "WindowClass", title, control, 7).unwrap()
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
}
