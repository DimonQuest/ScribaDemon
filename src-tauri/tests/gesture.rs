use scribademon::gesture::{Action, Gesture};

#[test]
fn a_single_tap_toggles_after_the_pairing_window() {
    let mut keys = Gesture::default();
    assert_eq!(keys.observe(0, true, false, false, false), None);
    assert_eq!(keys.observe(60, false, false, false, false), None);
    // While the pairing window runs nothing fires yet.
    assert_eq!(keys.observe(300, false, false, false, false), None);
    assert_eq!(
        keys.observe(520, false, false, false, false),
        Some(Action::Toggle)
    );
    // The next single tap toggles again.
    assert_eq!(keys.observe(600, true, false, false, false), None);
    assert_eq!(keys.observe(650, false, false, false, false), None);
    assert_eq!(
        keys.observe(1120, false, false, false, false),
        Some(Action::Toggle)
    );
}

#[test]
fn a_quick_double_tap_toggles_once() {
    let mut keys = Gesture::default();
    assert_eq!(keys.observe(0, true, false, false, false), None);
    assert_eq!(keys.observe(60, false, false, false, false), None);
    assert_eq!(keys.observe(220, true, false, false, false), None);
    assert_eq!(
        keys.observe(280, false, false, false, false),
        Some(Action::Toggle)
    );
    // The pair must not produce a second toggle later.
    assert_eq!(keys.observe(760, false, false, false, false), None);
}

#[test]
fn using_copy_or_paste_resets_the_tap_pair() {
    let mut keys = Gesture::default();
    for (time, down, chord) in [
        (0, true, false),
        (45, false, false),
        (100, true, false),
        (132, true, true),
        (165, false, false),
    ] {
        assert_eq!(keys.observe(time, down, chord, false, false), None);
    }
}

#[test]
fn hold_is_opt_in_and_release_ends_only_that_recording() {
    for enabled in [false, true] {
        let mut keys = Gesture::default();
        keys.observe(0, true, false, false, enabled);
        assert_eq!(
            keys.observe(450, true, false, false, enabled),
            enabled.then_some(Action::Start)
        );
        assert_eq!(keys.observe(600, true, false, false, enabled), None);
        assert_eq!(
            keys.observe(800, false, false, false, enabled),
            enabled.then_some(Action::Stop)
        );
    }
}

#[test]
fn escape_suppresses_hold_release_and_never_toggles() {
    let mut keys = Gesture::default();
    keys.observe(0, true, false, false, true);
    keys.observe(500, true, false, false, true);
    assert_eq!(
        keys.observe(510, true, false, true, true),
        Some(Action::Cancel)
    );
    assert_eq!(keys.observe(555, true, false, true, true), None);
    assert_eq!(keys.observe(660, false, false, false, true), None);
}
