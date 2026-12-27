use crate::{SpeechEngine, SpeechError};
use std::{
    io::{Cursor, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
};

/// A trusted, local Vulkan-only whisper.cpp CLI paired with a CPU recognizer.
/// None selects the runtime default GPU. Indices refer to the runtime, not DXGI.
pub struct Vulkan<C> {
    cli: PathBuf,
    model: PathBuf,
    device: u32,
    cpu: C,
    accelerated: bool,
}

impl<C: SpeechEngine> Vulkan<C> {
    pub fn new(cli: PathBuf, model: PathBuf, device: Option<u32>, cpu: C) -> Self {
        Self {
            cli,
            model,
            device: device.unwrap_or(0),
            cpu,
            accelerated: false,
        }
    }

    pub fn used_vulkan(&self) -> bool {
        self.accelerated
    }

    fn attempt(&self, samples: &[i16]) -> Option<String> {
        if !self.cli.is_absolute()
            || !self.model.is_absolute()
            || !self.model.is_file()
            || !self.cli.is_file()
            || self.device > i32::MAX as u32
        {
            return None;
        }
        let mut wav = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut wav,
            hound::WavSpec {
                channels: 1,
                sample_rate: 16000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .ok()?;
        for sample in samples {
            writer.write_sample(*sample).ok()?;
        }
        writer.finalize().ok()?;
        let mut child = Command::new(&self.cli)
            .current_dir(self.cli.parent()?)
            .arg("--model")
            .arg(&self.model)
            .args(["--language", "auto", "--no-timestamps", "-", "--device"])
            .arg(self.device.to_string())
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;
        let mut input = child.stdin.take()?;
        // Drain both output streams concurrently with input, even for long recordings.
        let output = std::thread::scope(|scope| {
            let sending = scope.spawn(move || input.write_all(wav.get_ref()));
            let output = child.wait_with_output();
            sending.join().ok()?.ok()?;
            output.ok()
        })?;
        let proof = format!(
            "whisper_backend_init_gpu: using Vulkan{} backend",
            self.device
        );
        if !output.status.success()
            || !String::from_utf8_lossy(&output.stderr)
                .lines()
                .any(|line| line.trim() == proof)
        {
            return None;
        }
        Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
    }
}

impl<C: SpeechEngine> SpeechEngine for Vulkan<C> {
    fn transcribe(&mut self, samples: &[i16]) -> Result<String, SpeechError> {
        self.accelerated = false;
        if samples.iter().all(|&s| s == 0) {
            return Ok(String::new());
        }
        if let Some(text) = self.attempt(samples) {
            self.accelerated = true;
            return Ok(text);
        }
        self.cpu.transcribe(samples)
    }
}
