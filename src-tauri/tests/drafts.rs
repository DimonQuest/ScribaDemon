use scribademon::drafts::{DraftStore, MemoryDrafts};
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
        let id = store.save(None, title, source, 0, 10).unwrap();
        store
            .save(Some(id), title, "edited-private-content", 0, 11)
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
    assert!(store.save(Some(id), title, "late text", 0, 13).is_err());
    assert!(store.list(13).unwrap().is_empty());
}

#[test]
fn keeps_a_separate_editable_draft_per_input_place() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    {
        let store = DraftStore::open(&path).unwrap();
        store.save_place("telegram", "", "привет", 0, 10).unwrap();
        store.save_place("browser", "", "hello", 0, 11).unwrap();
        assert_eq!(
            store.place_draft("telegram", 12).unwrap().unwrap().text,
            "привет"
        );
        assert_eq!(
            store.place_draft("browser", 12).unwrap().unwrap().text,
            "hello"
        );
        // Manual editing keeps the same place draft instead of creating a second one.
        let id = store.save_place("telegram", "", "привет, как дела", 0, 13).unwrap();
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
    store.save_place("telegram", "", "привет", 0, 10).unwrap();
    let binding = store.bind("telegram", 11).unwrap();
    // A second dictation completes in another place while the first is late.
    store.save_place("browser", "", "hello", 0, 12).unwrap();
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
    store.save_place("telegram", "", "привет", 0, 11).unwrap();
    store.delete_place("telegram").unwrap();
    assert_eq!(store.finish(&binding, "поздний фрагмент", 12), Err("deleted"));
    assert!(store.place_draft("telegram", 13).unwrap().is_none());
}

#[test]
fn late_fragment_never_overwrites_manual_edits() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save_place("telegram", "", "привет", 0, 10).unwrap();
    let binding = store.bind("telegram", 11).unwrap();
    store
        .save_place("telegram", "", "привет, отредактировано вручную", 0, 12)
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
    let id = store.save_place("telegram", "", "привет", 0, 10).unwrap();
    let binding = store.bind("telegram", 11).unwrap();
    // Editing through the general drafts UI bumps the same revision.
    store
        .save(Some(id), "", "привет, правка", 0, 12)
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
    store.save_place("telegram", "label", "привет", 0, 11).unwrap();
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
        store.save_place("telegram", "", "привет", 0, 11).unwrap();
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
    store.save_place("telegram", "", "привет", 0, 100).unwrap();
    store.set_retention(1).unwrap();
    assert!(store.place_draft("telegram", 100 + 86_400).unwrap().is_none());
    assert!(store.list(100 + 86_400).unwrap().is_empty());
}

#[test]
fn enforces_retention_without_restoring_deleted_content() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save(None, "", "previous words", 0, 100).unwrap();
    assert_eq!(store.list(101).unwrap()[0].title, "");
    store.set_retention(1).unwrap();
    assert!(store.list(100 + 86_400).unwrap().is_empty());
    store.set_retention(7).unwrap();
    assert!(store.list(101).unwrap().is_empty());
}

#[test]
fn incognito_drafts_stay_in_memory_and_leave_no_plaintext_on_disk() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    let disk = DraftStore::open(&path).unwrap();
    let mut memory = MemoryDrafts::new();

    let id = memory.save(None, "incognito note", "secret-utterance", 0).unwrap();
    assert!(id < 0, "memory drafts must not share ids with the store");
    memory
        .save(Some(id), "incognito note", "edited-secret", 0)
        .unwrap();
    assert_eq!(memory.list()[0].text, "edited-secret");
    assert!(disk.list(0).unwrap().is_empty());

    let raw = std::fs::read(&path).unwrap();
    for plaintext in ["secret-utterance", "edited-secret", "incognito note"] {
        assert!(
            !raw.windows(plaintext.len()).any(|w| w == plaintext.as_bytes()),
            "plaintext found on disk: {plaintext}"
        );
    }

    memory.delete(id).unwrap();
    assert!(memory.list().is_empty());
    assert!(memory.save(Some(id), "", "late text", 0).is_err());
    assert!(memory.save(None, "", &"x".repeat(2_000_001), 0).is_err());
    assert!(memory.save(None, &"t".repeat(1025), "ok", 0).is_err());
}

#[test]
fn incognito_place_drafts_live_in_memory_with_the_same_late_result_rules() {
    let temp = scratch();
    let path = temp.path().join("drafts.sqlite");
    let disk = DraftStore::open(&path).unwrap();
    let mut memory = MemoryDrafts::new();

    let id = memory
        .save_place("telegram", "telegram.exe — Telegram", "привет", 0)
        .unwrap();
    assert!(id < 0);
    assert!(disk.place_draft("telegram", 10).unwrap().is_none());
    assert_eq!(
        memory.place_draft("telegram").unwrap().text,
        "привет"
    );
    let binding = memory.bind("telegram");
    assert!(binding.in_memory());
    memory.finish(&binding, "как дела").unwrap();
    assert_eq!(
        memory.place_draft("telegram").unwrap().text,
        "привет как дела"
    );
    assert_eq!(memory.finish(&binding, "поздно"), Err("stale"));

    let current = memory.bind("telegram");
    memory.delete_place("telegram").unwrap();
    assert!(memory.place_draft("telegram").is_none());
    assert_eq!(memory.finish(&current, "поздно"), Err("deleted"));
    // A fresh binding after the deletion may create the next memory draft.
    let fresh = memory.bind_labeled("telegram", "label");
    assert!(memory.finish(&fresh, "новое").unwrap() < 0);
    assert_eq!(memory.place_draft("telegram").unwrap().text, "новое");
    // The encrypted store was never touched by the incognito session.
    assert!(disk.list(20).unwrap().is_empty());
}

#[test]
fn checked_saves_never_overwrite_a_newer_revision_or_resurrect_a_deleted_draft() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let id = store.save_place("telegram", "", "первая", 0, 10).unwrap();
    // A second writer still holding revision 0 must fail instead of replacing
    // the revision-1 text produced by the first save (or a late fragment).
    store.finish(&store.bind("telegram", 11).unwrap(), "фрагмент", 12).unwrap();
    assert_eq!(store.save_place("telegram", "", "старая правка", 0, 13), Err("conflict"));
    assert_eq!(
        store.place_draft("telegram", 14).unwrap().unwrap().text,
        "первая фрагмент"
    );
    let current = store.place_draft("telegram", 14).unwrap().unwrap();
    assert_eq!(current.id, id);
    // A save with the current revision succeeds and bumps it again.
    assert_eq!(
        store.save_place("telegram", "", "осознанная правка", current.version, 15),
        Ok(id)
    );
    assert_eq!(
        store.place_draft("telegram", 16).unwrap().unwrap().text,
        "осознанная правка"
    );
    // A stale save after deletion reports `deleted` and never creates a row.
    store.delete_place("telegram").unwrap();
    assert_eq!(store.save_place("telegram", "", "воскрешение", 0, 17), Err("deleted"));
    assert!(store.place_draft("telegram", 18).unwrap().is_none());

    // The same rules hold for the incognito memory store.
    let mut memory = MemoryDrafts::new();
    let memory_id = memory
        .save_place("telegram", "", "первая", 0)
        .unwrap();
    memory.finish(&memory.bind("telegram"), "фрагмент").unwrap();
    assert_eq!(
        memory.save_place("telegram", "", "старая правка", 0),
        Err("conflict")
    );
    assert_eq!(
        memory.place_draft("telegram").unwrap().text,
        "первая фрагмент"
    );
    let current = memory.place_draft("telegram").unwrap();
    assert_eq!(current.id, memory_id);
    assert_eq!(
        memory.save_place("telegram", "", "осознанная правка", current.version),
        Ok(memory_id)
    );
    memory.delete_place("telegram").unwrap();
    assert_eq!(
        memory.save_place("telegram", "", "воскрешение", 0),
        Err("deleted")
    );
    assert!(memory.place_draft("telegram").is_none());
}

#[test]
fn disk_and_memory_general_drafts_reject_a_stale_version() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let id = store.save(None, "", "черновик", 0, 10).unwrap();
    store.save(Some(id), "", "первая правка", 0, 11).unwrap();
    assert_eq!(store.save(Some(id), "", "старая правка", 0, 12), Err("conflict"));
    assert_eq!(store.list(13).unwrap()[0].text, "первая правка");
    assert_eq!(store.save(Some(id), "", "вторая правка", 1, 14), Ok(id));
    assert_eq!(store.list(15).unwrap()[0].text, "вторая правка");

    let mut memory = MemoryDrafts::new();
    let memory_id = memory.save(None, "", "черновик", 0).unwrap();
    memory
        .save(Some(memory_id), "", "первая правка", 0)
        .unwrap();
    assert_eq!(
        memory.save(Some(memory_id), "", "старая правка", 0),
        Err("conflict")
    );
    assert_eq!(memory.list()[0].text, "первая правка");
}

#[test]
fn disk_and_memory_place_drafts_do_not_mix_bindings() {
    let temp = scratch();
    let disk = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let mut memory = MemoryDrafts::new();
    disk.save_place("telegram", "", "disk text", 0, 10).unwrap();
    memory
        .save_place("telegram", "", "memory text", 0)
        .unwrap();
    let disk_binding = disk.bind("telegram", 11).unwrap();
    let memory_binding = memory.bind("telegram");
    assert!(memory_binding.in_memory());
    assert!(!disk_binding.in_memory());
    assert_eq!(memory.finish(&disk_binding, "wrong store"), Err("store"));
    assert_eq!(memory.place_draft("telegram").unwrap().text, "memory text");
    assert!(disk.finish(&disk_binding, "disk addition", 12).unwrap() > 0);
    assert_eq!(
        disk.place_draft("telegram", 13).unwrap().unwrap().text,
        "disk text disk addition"
    );
    assert_eq!(
        memory.place_draft("telegram").unwrap().text,
        "memory text"
    );
}
