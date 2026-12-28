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
