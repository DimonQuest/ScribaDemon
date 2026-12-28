use scribademon::drafts::DraftStore;
use std::path::PathBuf;

/// Writable scratch directory for store tests. The system temporary directory
/// is not writable for test processes in every environment, while the build
/// directory always is.
fn scratch() -> tempfile::TempDir {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let root = ROOT
        .get_or_init(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"))
        .clone();
    std::fs::create_dir_all(&root).expect("test scratch directory");
    tempfile::TempDir::new_in(root).expect("writable test scratch directory")
}

#[test]
fn restores_edits_without_plaintext_and_ignores_stale_updates_after_deletion() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    let source = "distinctive-dictation-text";
    let title = "my private note";
    let id = {
        let store = DraftStore::open(&path).unwrap();
        let id = store.save(None, title, source, 10).unwrap();
        store
            .save(Some(id), title, "edited-private-content", 11)
            .unwrap();
        id
    };
    let raw = std::fs::read(&path).unwrap();
    for plaintext in [source, title, "edited-private-content"] {
        assert!(!raw
            .windows(plaintext.len())
            .any(|window| window == plaintext.as_bytes()));
    }
    let store = DraftStore::open(&path).unwrap();
    assert_eq!(store.list(12).unwrap()[0].text, "edited-private-content");
    store.delete(id).unwrap();
    assert!(store.save(Some(id), title, "late text", 13).is_err());
    assert!(store.list(13).unwrap().is_empty());
}

#[test]
fn keeps_a_separate_editable_draft_per_input_place() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    {
        let store = DraftStore::open(&path).unwrap();
        store.save_place("telegram", "", "привет", 10).unwrap();
        store.save_place("browser", "", "hello", 11).unwrap();
        assert_eq!(
            store.place_draft("telegram", 12).unwrap().unwrap().text,
            "привет"
        );
        assert_eq!(
            store.place_draft("browser", 12).unwrap().unwrap().text,
            "hello"
        );
        // Manual editing keeps the same place draft instead of creating a second one.
        let id = store.save_place("telegram", "", "привет, как дела", 13).unwrap();
        assert_eq!(store.place_draft("telegram", 14).unwrap().unwrap().id, id);
        assert_eq!(store.list(14).unwrap().len(), 2);
    }
    // Auto-saved drafts survive a restart with their place binding.
    let store = DraftStore::open(&path).unwrap();
    let draft = store.place_draft("telegram", 15).unwrap().unwrap();
    assert_eq!(draft.text, "привет, как дела");
    assert_eq!(draft.place.as_deref(), Some("telegram"));
    assert!(store.place_draft("browser", 15).unwrap().is_some());
}

#[test]
fn late_fragment_finishes_only_into_the_original_place_draft() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save_place("telegram", "", "привет", 10).unwrap();
    let binding = store.bind("telegram", 11).unwrap();
    // A second dictation completes in another place while the first is late.
    store.save_place("browser", "", "hello", 12).unwrap();
    assert_eq!(
        store.finish(&binding, "как дела", 13).unwrap(),
        store.place_draft("telegram", 14).unwrap().unwrap().id
    );
    assert_eq!(
        store.place_draft("telegram", 14).unwrap().unwrap().text,
        "привет как дела"
    );
    assert_eq!(
        store.place_draft("browser", 14).unwrap().unwrap().text,
        "hello"
    );
}

#[test]
fn late_fragment_never_resurrects_a_deleted_place_draft() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let binding = store.bind("telegram", 10).unwrap();
    store.save_place("telegram", "", "привет", 11).unwrap();
    store.delete_place("telegram").unwrap();
    assert_eq!(store.finish(&binding, "поздний фрагмент", 12), Err("deleted"));
    assert!(store.place_draft("telegram", 13).unwrap().is_none());
}

#[test]
fn late_fragment_never_overwrites_manual_edits() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save_place("telegram", "", "привет", 10).unwrap();
    let binding = store.bind("telegram", 11).unwrap();
    store
        .save_place("telegram", "", "привет, отредактировано вручную", 12)
        .unwrap();
    assert_eq!(store.finish(&binding, "поздний фрагмент", 13), Err("stale"));
    assert_eq!(
        store.place_draft("telegram", 14).unwrap().unwrap().text,
        "привет, отредактировано вручную"
    );
    // A stale binding never writes into another place either.
    assert!(store.place_draft("browser", 14).unwrap().is_none());
    assert_eq!(store.finish(&binding, "поздний фрагмент", 15), Err("stale"));
    assert!(store.place_draft("browser", 16).unwrap().is_none());
}

#[test]
fn binding_without_a_draft_creates_it_and_binds_later_finishes() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let binding = store.bind("telegram", 10).unwrap();
    assert_eq!(binding.place(), "telegram");
    let id = store.finish(&binding, "первый фрагмент", 11).unwrap();
    assert_eq!(store.place_draft("telegram", 12).unwrap().unwrap().id, id);
    // The finished draft is bound to the same place for the next fragment.
    let next = store.bind("telegram", 13).unwrap();
    store.finish(&next, "второй фрагмент", 14).unwrap();
    assert_eq!(
        store.place_draft("telegram", 15).unwrap().unwrap().text,
        "первый фрагмент второй фрагмент"
    );
    assert_eq!(store.finish(&binding, "третий", 16), Err("stale"));
}

#[test]
fn manual_save_of_a_place_draft_blocks_the_late_fragment() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let id = store.save_place("telegram", "", "привет", 10).unwrap();
    let binding = store.bind("telegram", 11).unwrap();
    // Editing through the general drafts UI bumps the same revision.
    store
        .save(Some(id), "", "привет, правка", 12)
        .unwrap();
    assert_eq!(store.finish(&binding, "поздно", 13), Err("stale"));
    assert_eq!(
        store.place_draft("telegram", 14).unwrap().unwrap().text,
        "привет, правка"
    );
    // Deleting by id is the same as deleting by place for late results.
    let binding = store.bind("telegram", 15).unwrap();
    store.delete(id).unwrap();
    assert_eq!(store.finish(&binding, "ещё позже", 16), Err("deleted"));
    assert!(store.place_draft("telegram", 17).unwrap().is_none());
}

#[test]
fn deleting_a_place_draft_created_after_binding_never_resurrects_it() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let binding = store.bind_labeled("telegram", "telegram.exe — Telegram", 10).unwrap();
    store.save_place("telegram", "label", "привет", 11).unwrap();
    store.delete_place("telegram").unwrap();
    assert_eq!(store.finish(&binding, "поздний фрагмент", 12), Err("deleted"));
    // A fresh binding after the deletion may still create the next draft.
    let fresh = store.bind("telegram", 13).unwrap();
    let id = store.finish(&fresh, "новый фрагмент", 14).unwrap();
    let draft = store.place_draft("telegram", 15).unwrap().unwrap();
    assert_eq!(draft.id, id);
    assert_eq!(draft.text, "новый фрагмент");
    assert_eq!(draft.title, "");
}

#[test]
fn finishing_a_new_place_draft_keeps_the_encrypted_label_and_skips_blanks() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    {
        let store = DraftStore::open(&path).unwrap();
        let binding = store
            .bind_labeled("browser", "browser.exe — Private chat", 10)
            .unwrap();
        assert_eq!(store.finish(&binding, "   \n ", 11), Err("size"));
        assert!(store.place_draft("browser", 12).unwrap().is_none());
        store.finish(&binding, " hello ", 13).unwrap();
        let draft = store.place_draft("browser", 14).unwrap().unwrap();
        assert_eq!(draft.title, "browser.exe — Private chat");
        assert_eq!(draft.text, "hello");
    }
    let raw = std::fs::read(&path).unwrap();
    for plaintext in ["Private chat", "hello"] {
        assert!(!raw.windows(plaintext.len()).any(|window| window == plaintext.as_bytes()));
    }
}

#[test]
fn binding_without_a_draft_does_not_survive_expiry_or_restart_after_deletion() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    let binding = {
        let store = DraftStore::open(&path).unwrap();
        let binding = store.bind("telegram", 10).unwrap();
        store.save_place("telegram", "", "привет", 11).unwrap();
        store.set_retention(1).unwrap();
        // Expiring the place draft must also count as a deletion.
        assert!(store.place_draft("telegram", 11 + 86_400).unwrap().is_none());
        binding
    };
    let store = DraftStore::open(&path).unwrap();
    assert_eq!(store.finish(&binding, "поздно", 11 + 2 * 86_400), Err("deleted"));
    assert!(store.place_draft("telegram", 11 + 2 * 86_400).unwrap().is_none());
}

#[test]
fn retention_expires_place_drafts_too() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save_place("telegram", "", "привет", 100).unwrap();
    store.set_retention(1).unwrap();
    assert!(store.place_draft("telegram", 100 + 86_400).unwrap().is_none());
    assert!(store.list(100 + 86_400).unwrap().is_empty());
}

#[test]
fn enforces_retention_without_restoring_deleted_content() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save(None, "", "previous words", 100).unwrap();
    assert_eq!(store.list(101).unwrap()[0].title, "");
    store.set_retention(1).unwrap();
    assert!(store.list(100 + 86_400).unwrap().is_empty());
    store.set_retention(7).unwrap();
    assert!(store.list(101).unwrap().is_empty());
}
