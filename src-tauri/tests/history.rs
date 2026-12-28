use scribademon::history::HistoryStore;

#[test]
fn keeps_last_fifty_results_without_plaintext_and_hides_them_in_incognito() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.sqlite");
    let distinctive = "distinctive-history-utterance";
    {
        let store = HistoryStore::open(&path).unwrap();
        let privacy = store.privacy().unwrap();
        assert!(privacy.history_enabled);
        assert!(!privacy.incognito);
        assert!(!privacy.telemetry);

        for i in 0..55 {
            store.add(&format!("utterance-{i}"), i).unwrap();
        }
        let entries = store.list().unwrap();
        assert_eq!(entries.len(), 50);
        assert_eq!(entries[0].text, "utterance-54");
        assert_eq!(entries[49].text, "utterance-5");

        store.add(distinctive, 100).unwrap();
        assert_eq!(store.list().unwrap()[0].text, distinctive);
        assert_eq!(store.list().unwrap().len(), 50);

        store.set_incognito(true).unwrap();
        assert!(store
            .add("incognito-never-hits-disk", 101)
            .unwrap()
            .is_none());
        assert!(store.list().unwrap().is_empty());
    }

    let raw = std::fs::read(&path).unwrap();
    for plaintext in [distinctive, "utterance-54", "incognito-never-hits-disk"] {
        assert!(
            !raw.windows(plaintext.len()).any(|w| w == plaintext.as_bytes()),
            "plaintext found on disk: {plaintext}"
        );
    }

    // Reopening after a failure keeps incognito and restores the earlier history.
    let store = HistoryStore::open(&path).unwrap();
    assert!(store.privacy().unwrap().incognito);
    assert!(store.list().unwrap().is_empty());
    store.set_incognito(false).unwrap();
    let entries = store.list().unwrap();
    assert_eq!(entries.len(), 50);
    assert_eq!(entries[0].text, distinctive);
}

#[test]
fn disabling_history_stops_recording_and_clearing_forgets_everything() {
    let temp = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(&temp.path().join("history.sqlite")).unwrap();
    store.add("kept words", 1).unwrap();

    store.set_history_enabled(false).unwrap();
    assert!(store.add("skipped words", 2).unwrap().is_none());
    assert!(store.list().unwrap().is_empty());

    // Disabling hides but does not delete; clearing deletes for good.
    store.set_history_enabled(true).unwrap();
    let entries = store.list().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].text, "kept words");

    store.clear().unwrap();
    assert!(store.list().unwrap().is_empty());
    assert!(store.add("fresh words", 3).unwrap().is_some());
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn blank_results_are_never_stored() {
    let temp = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(&temp.path().join("history.sqlite")).unwrap();
    assert!(store.add("   \n\t ", 1).unwrap().is_none());
    assert!(store.list().unwrap().is_empty());
}
