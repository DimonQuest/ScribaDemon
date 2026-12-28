use scribademon::drafts::DraftStore;
use scribademon::place::{
    classify, Ambiguity, Automation, Captured, Context, ContextKind, Decision,
};
use std::path::PathBuf;

fn scratch() -> tempfile::TempDir {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let root = ROOT
        .get_or_init(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"))
        .clone();
    std::fs::create_dir_all(&root).expect("test scratch directory");
    tempfile::TempDir::new_in(root).expect("writable test scratch directory")
}

fn facts(process: &str, title: &str, automation: Automation) -> Captured {
    Captured {
        process: process.into(),
        window_class: "WindowClass".into(),
        window_title: title.into(),
        control_class: "Edit".into(),
        control_id: 7,
        automation,
    }
}

fn chat(name: &str) -> Automation {
    Automation::Found(Context {
        kind: ContextKind::Chat,
        title: name.into(),
        resource: None,
    })
}

fn key(facts: Captured) -> String {
    match classify(facts) {
        Decision::Place(place) => place.key(),
        other => panic!("expected a reliably identified place, got {other:?}"),
    }
}

#[test]
fn chats_tabs_and_documents_get_independent_drafts_and_late_results_stay_in_their_own() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();
    let alice = key(facts("Telegram.exe", "Telegram", chat("Alice")));
    let bob = key(facts("Telegram.exe", "Telegram", chat("Bob")));
    let inbox = key(facts(
        "chrome.exe",
        "Inbox - Google Chrome",
        Automation::NoContext,
    ));
    let sent = key(facts(
        "chrome.exe",
        "Sent - Google Chrome",
        Automation::NoContext,
    ));
    let notes = key(facts(
        "notepad.exe",
        "notes.txt - Notepad",
        Automation::NoContext,
    ));
    let report = key(facts(
        "notepad.exe",
        "report.docx - Notepad",
        Automation::NoContext,
    ));
    let mut all = vec![
        alice.clone(),
        bob.clone(),
        inbox.clone(),
        sent.clone(),
        notes.clone(),
        report.clone(),
    ];
    all.sort();
    all.dedup();
    assert_eq!(
        all.len(),
        6,
        "every chat, tab and document needs its own key"
    );

    // A late fragment of a session started in Alice's chat may create and
    // finish only Alice's draft, even though Bob, a tab and a document were
    // edited meanwhile in the same window and application.
    let binding = store
        .bind_labeled(&alice, "Telegram.exe — Alice", 10)
        .unwrap();
    store.save_place(&bob, "", "Bob text", 0, 11).unwrap();
    store.save_place(&inbox, "", "Inbox text", 0, 11).unwrap();
    store.save_place(&notes, "", "Notes text", 0, 11).unwrap();
    store.finish(&binding, "Alice late fragment", 12).unwrap();

    let text = |place: &str| {
        store
            .place_draft(place, 13)
            .unwrap()
            .map(|draft| draft.text)
            .unwrap_or_default()
    };
    assert_eq!(text(&alice), "Alice late fragment");
    assert_eq!(text(&bob), "Bob text");
    assert_eq!(text(&inbox), "Inbox text");
    assert_eq!(text(&notes), "Notes text");
    assert_eq!(text(&sent), "");
    assert_eq!(text(&report), "");
}

#[test]
fn title_churn_keeps_one_draft_for_a_chat_tab_and_document() {
    let temp = scratch();
    let store = DraftStore::open(&temp.path().join("drafts.sqlite")).unwrap();

    // Telegram keeps an application-only title; UI Automation names the chat.
    let chat_before = key(facts("Telegram.exe", "Telegram", chat("Alice")));
    let chat_after = key(facts("Telegram.exe", "(7) Telegram — Alice", chat("Alice")));
    assert_eq!(chat_before, chat_after);

    // Titles with unread counters and unsaved markers map to the same place.
    let tab_before = key(facts(
        "chrome.exe",
        "Inbox (3) - Gmail",
        Automation::Unavailable,
    ));
    let tab_after = key(facts(
        "chrome.exe",
        "Inbox (4) - Gmail",
        Automation::Unavailable,
    ));
    assert_eq!(tab_before, tab_after);

    let document_before = key(facts(
        "notepad.exe",
        "notes.txt - Notepad",
        Automation::NoContext,
    ));
    let document_after = key(facts(
        "notepad.exe",
        "* notes.txt - Notepad",
        Automation::NoContext,
    ));
    assert_eq!(document_before, document_after);

    // The draft bound under the first title is finished by a session that
    // observes the decorated title: no spurious second draft appears.
    let binding = store.bind(&chat_before, 10).unwrap();
    store.finish(&binding, "hello", 11).unwrap();
    let binding = store.bind(&tab_after, 12).unwrap();
    store.finish(&binding, "mail", 13).unwrap();
    assert_eq!(store.list(14).unwrap().len(), 2);
    assert_eq!(
        store.place_draft(&chat_after, 14).unwrap().unwrap().text,
        "hello"
    );
    assert_eq!(
        store.place_draft(&tab_before, 14).unwrap().unwrap().text,
        "mail"
    );
}

#[test]
fn chats_inside_a_browser_window_get_independent_places_without_a_resource() {
    // The window title names only the site; UI Automation names the chat. A
    // missing resource must not make both chats fall back to the same title
    // context ("Telegram").
    let alice = key(facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        chat("Alice"),
    ));
    let bob = key(facts("chrome.exe", "Telegram - Google Chrome", chat("Bob")));
    assert_ne!(alice, bob);
    // A resource still distinguishes equal chat names.
    let first = key(facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        Automation::Found(Context {
            kind: ContextKind::Chat,
            title: "Saved Messages".into(),
            resource: Some("chat:one".into()),
        }),
    ));
    let second = key(facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        Automation::Found(Context {
            kind: ContextKind::Chat,
            title: "Saved Messages".into(),
            resource: Some("chat:two".into()),
        }),
    ));
    assert_ne!(first, second);
}

#[test]
fn equal_visible_titles_never_bind_a_place_or_deliver_a_late_fragment() {
    let ambiguous = facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        Automation::Ambiguous(Ambiguity::Duplicate),
    );
    assert_eq!(
        classify(ambiguous),
        Decision::Manual(scribademon::place::ManualReason::Ambiguous)
    );
    let unsupported = facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        Automation::Ambiguous(Ambiguity::Unsupported),
    );
    assert_eq!(
        classify(unsupported),
        Decision::Manual(scribademon::place::ManualReason::Ambiguous)
    );
    // Only an explicit distinguishing resource yields two separate places.
    let first = key(facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        Automation::Found(Context {
            kind: ContextKind::Tab,
            title: "Telegram".into(),
            resource: Some("https://one.example".into()),
        }),
    ));
    let second = key(facts(
        "chrome.exe",
        "Telegram - Google Chrome",
        Automation::Found(Context {
            kind: ContextKind::Tab,
            title: "Telegram".into(),
            resource: Some("https://two.example".into()),
        }),
    ));
    assert_ne!(first, second);
}
