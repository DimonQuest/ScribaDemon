//! Offline spelling for the editable transcript window.
//!
//! Uses the Windows spell checker (the same dictionaries as Edge and Word),
//! so the text never leaves the machine. Russian words are checked with
//! `ru-RU`; Latin words that the Russian checker flags are re-checked with
//! `en-US`, so mixed Russian/English dictation is not marked wrong.

use windows::core::HSTRING;
use windows::Win32::Globalization::{
    ISpellChecker, ISpellCheckerFactory, ISpellingError, SpellCheckerFactory,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};

#[derive(Debug, serde::Serialize)]
pub struct SpellIssue {
    /// UTF-16 code unit offset and length in the original text (the same
    /// units as JavaScript string indexes and textarea selection offsets).
    pub start: u32,
    pub length: u32,
    pub suggestions: Vec<String>,
}

struct Com(bool);

impl Com {
    fn new() -> Self {
        // RPC_E_CHANGED_MODE means COM is already initialized on this thread;
        // then this call does not own a reference and must not uninitialize.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Returns the misspelled words of `text` with a few offline suggestions each.
/// An unavailable spell checker (no language data, COM failure) simply yields
/// no marks instead of failing the dictation.
#[tauri::command]
pub async fn spell_check(text: String) -> Vec<SpellIssue> {
    tauri::async_runtime::spawn_blocking(move || check(&text))
        .await
        .unwrap_or_default()
}

fn check(text: &str) -> Vec<SpellIssue> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    unsafe { collect(text) }.unwrap_or_default()
}

unsafe fn collect(text: &str) -> windows::core::Result<Vec<SpellIssue>> {
    let _com = Com::new();
    let factory: ISpellCheckerFactory =
        CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)?;
    let ru_tag = HSTRING::from("ru-RU");
    let en_tag = HSTRING::from("en-US");
    if !factory.IsSupported(&ru_tag)?.as_bool() {
        return Ok(Vec::new());
    }
    let ru = factory.CreateSpellChecker(&ru_tag)?;
    let en = if factory.IsSupported(&en_tag)?.as_bool() {
        Some(factory.CreateSpellChecker(&en_tag)?)
    } else {
        None
    };
    let text16: Vec<u16> = text.encode_utf16().collect();
    let check_text = HSTRING::from(text);
    let errors = ru.Check(&check_text)?;
    let mut issues = Vec::new();
    loop {
        let mut error: Option<ISpellingError> = None;
        let _ = errors.Next(&mut error);
        let Some(error) = error else { break };
        let start = error.StartIndex()?;
        let length = error.Length()?;
        let word = segment(&text16, start, length);
        let latin = !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '\'' || c == '-');
        if latin {
            if let Some(en) = &en {
                let word16 = HSTRING::from(word.as_str());
                let mut found: Option<ISpellingError> = None;
                let _ = en.Check(&word16)?.Next(&mut found);
                if found.is_none() {
                    continue;
                }
                issues.push(SpellIssue {
                    start,
                    length,
                    suggestions: suggestions(en, &word),
                });
                continue;
            }
        }
        issues.push(SpellIssue {
            start,
            length,
            suggestions: suggestions(&ru, &word),
        });
    }
    Ok(issues)
}

fn segment(text: &[u16], start: u32, length: u32) -> String {
    let from = start as usize;
    let to = from.saturating_add(length as usize).min(text.len());
    if from >= to {
        return String::new();
    }
    String::from_utf16_lossy(&text[from..to])
}

unsafe fn suggestions(checker: &ISpellChecker, word: &str) -> Vec<String> {
    let mut result = Vec::new();
    let Ok(enumeration) = checker.Suggest(&HSTRING::from(word)) else {
        return result;
    };
    let mut buffer: [windows::core::PWSTR; 1] = [windows::core::PWSTR(std::ptr::null_mut())];
    let mut fetched = 0u32;
    loop {
        let hr = enumeration.Next(&mut buffer, Some(&mut fetched));
        if hr.is_err() || fetched == 0 {
            break;
        }
        if !buffer[0].is_null() {
            if let Ok(word) = buffer[0].to_string() {
                result.push(word);
            }
            CoTaskMemFree(Some(buffer[0].0 as *const core::ffi::c_void));
        }
        if result.len() >= 6 {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::check;

    /// Uses the Windows spell-check dictionaries installed on this machine.
    #[test]
    #[ignore]
    fn marks_a_misspelled_russian_word_with_suggestions() {
        let issues = check("превет как дела");
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].start, 0);
        assert_eq!(issues[0].length, 6);
        assert!(
            issues[0]
                .suggestions
                .iter()
                .any(|word| word.eq_ignore_ascii_case("привет")),
            "{issues:?}"
        );
        // Correct Russian and a known English word pass.
        assert!(check("привет hello world").is_empty());
    }
}
