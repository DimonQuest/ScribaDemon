use scriba_speech::{SpeechEngine, Vosk};
use std::path::PathBuf;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let runtime = args.next().ok_or("Expected Vosk runtime directory")?;
    let model = args.next().ok_or("Expected model directory")?;
    let audio = args.next().ok_or("Expected a mono 16 kHz PCM16 WAV")?;
    let mut reader = hound::WavReader::open(audio)?;
    let spec = reader.spec();
    if spec.channels != 1
        || spec.sample_rate != 16000
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        return Err("Expected a mono 16 kHz PCM16 WAV".into());
    }
    let samples = reader.samples::<i16>().collect::<Result<Vec<_>, _>>()?;
    let start = Instant::now();
    let cpu = Vosk::open(&runtime, &model).map_err(|e| e.to_string())?;
    let mut engine = match (args.next(), args.next()) {
        (Some(cli), Some(model)) => {
            let device = args
                .next()
                .map(|arg| arg.to_string_lossy().parse::<u32>())
                .transpose()?;
            scriba_speech::vulkan::Vulkan::new(cli, model, device, cpu)
        }
        (None, None) => {
            scriba_speech::vulkan::Vulkan::new(PathBuf::new(), PathBuf::new(), None, cpu)
        }
        _ => return Err("Expected Vulkan CLI and Whisper model".into()),
    };
    let text = engine.transcribe(&samples)?;
    let first_gpu = engine.used_vulkan();
    let cold = start.elapsed().as_millis();
    let start = Instant::now();
    let warmed = engine.transcribe(&samples)?;
    println!(
        "{}",
        serde_json::json!({
            "coldMs": cold, "warmMs": start.elapsed().as_millis(),
            "cold": text, "warm": warmed, "firstVulkan": first_gpu, "secondVulkan": engine.used_vulkan()
        })
    );
    Ok(())
}
