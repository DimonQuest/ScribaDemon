use scriba_speech::{vulkan::Vulkan, SpeechEngine, SpeechError};
use std::process::Command;

struct Cpu;
impl SpeechEngine for Cpu {
    fn transcribe(&mut self, audio: &[i16]) -> Result<String, SpeechError> {
        assert_eq!(audio, &[0x1234, -6]);
        Ok("cpu".into())
    }
}

#[test]
fn selects_device_or_retries_the_original_audio_on_cpu() {
    let exe = std::env::current_exe()
        .unwrap()
        .with_file_name(format!("cli-{}.exe", std::process::id()));
    assert!(Command::new("rustc")
        .args(["tests/fixture/cli.rs", "-o"])
        .arg(&exe)
        .status()
        .unwrap()
        .success());
    for (device, expected) in [
        (None, "local 0"),
        (Some(2), "local 2"),
        (Some(3), "cpu"),
        (Some(4), "cpu"),
    ] {
        let mut engine = Vulkan::new(
            exe.clone(),
            std::env::current_dir().unwrap().join("Cargo.toml"),
            device,
            Cpu,
        );
        assert_eq!(engine.transcribe(&[0x1234, -6]).unwrap(), expected);
        assert_eq!(engine.used_vulkan(), expected != "cpu");
    }
    std::fs::remove_file(exe).unwrap();
}
