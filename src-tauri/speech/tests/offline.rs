use scriba_speech::{SpeechError, Vosk};

#[test]
#[ignore = "Requires local Vosk runtime, models, and synthetic clips. See docs/offline.md"]
fn streaming_preview_keeps_boundaries_and_matches_batch_output() {
    use scriba_speech::SpeechEngine;
    use std::{env, path::PathBuf};
    let cache = PathBuf::from(env::var_os("ASR_CACHE").unwrap());
    let audio = PathBuf::from(env::var_os("ASR_CLIPS").unwrap()).join("en.wav");
    let mut wav = hound::WavReader::open(audio).unwrap();
    let samples = wav.samples::<i16>().collect::<Result<Vec<_>, _>>().unwrap();
    let mut model = Vosk::open(
        &cache.join("venv/Lib/site-packages/vosk"),
        &cache.join("vosk-model-small-en-us-0.15"),
    )
    .unwrap();
    let start = std::time::Instant::now();
    let mut first = None;
    let mut stream = model.stream().unwrap();
    for (index, chunk) in samples.chunks(4000).enumerate() {
        stream.push(chunk).unwrap();
        if first.is_none() && !stream.preview().unwrap().is_empty() {
            first = Some((index + 1, start.elapsed()));
        }
    }
    let finishing = std::time::Instant::now();
    let received = stream.finish().unwrap();
    println!(
        "First preview: {:?}; final flush: {:?}",
        first,
        finishing.elapsed()
    );
    assert!(first.unwrap().0 < samples.len().div_ceil(4000));
    assert!(received.contains("order"));
    assert_eq!(received, model.transcribe(&samples).unwrap());
}
use std::path::Path;

#[test]
fn missing_model_reports_local_recovery_before_loading_the_engine() {
    let result = Vosk::open(Path::new("absent-engine"), Path::new("absent-model"));
    assert!(matches!(result, Err(SpeechError::MissingModel)));
}

#[test]
#[ignore = "Requires local Vosk runtime, models, and synthetic clips. See docs/offline.md"]
fn synthetic_speech_and_following_silence_stay_separate() {
    use scriba_speech::SpeechEngine;
    use std::{env, path::PathBuf};
    let cache = PathBuf::from(env::var_os("ASR_CACHE").expect("Set ASR_CACHE"));
    let clips = PathBuf::from(env::var_os("ASR_CLIPS").expect("Set ASR_CLIPS"));
    let runtime = cache.join("venv/Lib/site-packages/vosk");
    let samples = |name: &str| {
        let mut reader = hound::WavReader::open(clips.join(name)).unwrap();
        reader
            .samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    for (model, clip, word) in [
        ("vosk-model-small-ru-0.22", "ru.wav", "заказ"),
        ("vosk-model-small-en-us-0.15", "en.wav", "order"),
    ] {
        let mut engine = Vosk::open(&runtime, &cache.join(model)).unwrap();
        let text = engine.transcribe(&samples(clip)).unwrap();
        assert!(text.contains(word), "Missing {word} in {clip}");
        assert_eq!(engine.transcribe(&samples("silence.wav")).unwrap(), "");
    }
}
