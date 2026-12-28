use scribademon::{Onboarding, Preferences};

#[test]
fn wizard_completion_and_choices_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    let prefs = Preferences::open(&path).unwrap();
    assert_eq!(prefs.onboarding().unwrap(), Onboarding::default());

    prefs
        .set_onboarding(&Onboarding {
            done: true,
            profile: "lite".to_owned(),
            language: "en".to_owned(),
        })
        .unwrap();
    drop(prefs);

    let reopened = Preferences::open(&path).unwrap();
    assert_eq!(
        reopened.onboarding().unwrap(),
        Onboarding {
            done: true,
            profile: "lite".to_owned(),
            language: "en".to_owned(),
        }
    );
}

#[test]
fn a_fresh_install_is_not_marked_complete() {
    let dir = tempfile::tempdir().unwrap();
    let prefs = Preferences::open(&dir.path().join("settings.sqlite")).unwrap();
    let state = prefs.onboarding().unwrap();
    assert!(!state.done);
    assert!(state.profile.is_empty());
    assert!(state.language.is_empty());
}

#[test]
fn an_existing_settings_database_gains_the_onboarding_table() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    {
        // A database created before the wizard existed: only launch and translation.
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE launch (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                start_hidden INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO launch(id, start_hidden) VALUES(1, 1);
            CREATE TABLE translation (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                enabled INTEGER NOT NULL DEFAULT 1,
                python TEXT NOT NULL DEFAULT '',
                worker TEXT NOT NULL DEFAULT '',
                models TEXT NOT NULL DEFAULT ''
            );
            INSERT INTO translation(id, enabled) VALUES(1, 0);",
        )
        .unwrap();
    }

    let prefs = Preferences::open(&path).unwrap();
    assert_eq!(prefs.onboarding().unwrap(), Onboarding::default());
    assert!(prefs.start_hidden().unwrap());
    assert!(!prefs.translation_settings().unwrap().enabled);

    prefs
        .set_onboarding(&Onboarding {
            done: true,
            profile: "lite".to_owned(),
            language: "ru".to_owned(),
        })
        .unwrap();
    drop(prefs);
    assert!(Preferences::open(&path).unwrap().onboarding().unwrap().done);
}

#[test]
fn the_wizard_can_reopen_and_update_its_choices() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    let prefs = Preferences::open(&path).unwrap();
    prefs
        .set_onboarding(&Onboarding {
            done: true,
            profile: "lite".to_owned(),
            language: "ru".to_owned(),
        })
        .unwrap();
    // Reopening the wizard and changing the language updates the stored choice.
    prefs
        .set_onboarding(&Onboarding {
            done: true,
            profile: "lite".to_owned(),
            language: "en".to_owned(),
        })
        .unwrap();
    let state = prefs.onboarding().unwrap();
    assert_eq!(state.language, "en");
    assert_eq!(state.profile, "lite");
    assert!(state.done);
}
