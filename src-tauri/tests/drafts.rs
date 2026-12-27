use scribademon::drafts::DraftStore;

#[test]
fn restores_edits_without_plaintext_and_ignores_stale_updates_after_deletion() {
    let temp = tempfile::tempdir().unwrap();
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
fn enforces_retention_without_restoring_deleted_content() {
    let temp = tempfile::tempdir().unwrap();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    store.save(None, "", "previous words", 100).unwrap();
    assert_eq!(store.list(101).unwrap()[0].title, "");
    store.set_retention(1).unwrap();
    assert!(store.list(100 + 86_400).unwrap().is_empty());
    store.set_retention(7).unwrap();
    assert!(store.list(101).unwrap().is_empty());
}
