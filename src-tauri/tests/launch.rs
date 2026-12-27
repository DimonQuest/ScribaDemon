use scribademon::Preferences;

#[test]
fn first_launch_shows_settings_and_remembers_the_users_choice_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    let prefs = Preferences::open(&path).unwrap();
    assert!(!prefs.start_hidden().unwrap());
    prefs.set_start_hidden(true).unwrap();
    drop(prefs);
    assert!(Preferences::open(&path).unwrap().start_hidden().unwrap());
}
