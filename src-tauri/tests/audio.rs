use scribademon::audio::Input;

#[test]
fn stereo_capture_becomes_16khz_mono_across_callbacks() {
    let mut input = Input::new(48000, 2, true);
    input.push(&[1., 0., 1., 0.]);
    input.push(&[1., 0., 0., 0., 0., 0., 0., 0.]);
    assert_eq!(input.samples(), &[16384, 0]);
}

#[test]
fn device_test_reports_level_without_keeping_audio() {
    let mut input = Input::new(16000, 1, false);
    input.push(&[0., -0.5, 0.1]);
    assert_eq!(input.level(), 50);
    assert!(input.samples().is_empty());
}
