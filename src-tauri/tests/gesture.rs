use scribademon::gesture::{Action, Gesture};

#[test]
fn right_control_toggles_on_second_release_only() {
    let mut keys = Gesture::default();
    assert_eq!(keys.observe(0, true, false, false, false), None);
    assert_eq!(keys.observe(60, false, false, false, false), None);
    assert_eq!(keys.observe(220, true, false, false, false), None);
    assert_eq!(
        keys.observe(280, false, false, false, false),
        Some(Action::Toggle)
    );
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
