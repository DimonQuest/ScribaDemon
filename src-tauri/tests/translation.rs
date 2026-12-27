use scribademon::translation::{self, Language, Plan, Settings, Translator, TranslatorConfig};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

fn powershell() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot"))
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

const FAKE_WORKER: &str = r##"$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.Encoding]::UTF8
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $request = $null
  try { $request = $line | ConvertFrom-Json } catch { }
  $text = if ($request -and $request.text) { [string]$request.text } else { '' }
  if ($text -like '@hang*') { Start-Sleep -Seconds 30; continue }
  if ($text -like '@crash*') { exit 3 }
  if ($text -like '@malformed*') { [Console]::Out.WriteLine('not json'); [Console]::Out.Flush(); continue }
  $status = 'translated'
  if ($text -like '@missing*') { $status = 'missing' }
  elseif ($text -like '@invalid*') { $status = 'invalid' }
  elseif ($text -like '@unsupported*') { $status = 'unsupported' }
  elseif ($text -like '@empty*') { $status = 'empty' }
  elseif ($text -like '@too_long*') { $status = 'too_long' }
  elseif ($text -like '@incomplete*') { $status = 'incomplete' }
  elseif ($text -like '@bad_request*') { $status = 'bad_request' }
  elseif ($text -like '@garbage*') { $status = 'something_else' }
  $out = if ($status -eq 'translated') { 'TR:' + $text } else { $text }
  $response = @{ text = $out; status = $status; ms = 1 } | ConvertTo-Json -Compress
  [Console]::Out.WriteLine($response)
  [Console]::Out.Flush()
}
"##;

fn fake_worker(dir: &Path, root: &Path, timeout: Duration) -> Translator {
    let script = dir.join("fake-worker.ps1");
    std::fs::write(&script, FAKE_WORKER).unwrap();
    Translator::new(TranslatorConfig {
        program: powershell(),
        args: vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            script.into_os_string(),
            root.as_os_str().to_os_string(),
        ],
        env: Vec::new(),
        timeout,
    })
}

#[test]
fn plan_uses_model_language_and_field_layout() {
    use Language::{En, Ru};
    assert_eq!(
        translation::plan(true, Some(Ru), Some(En)),
        Plan::Translate {
            source: Ru,
            target: En
        }
    );
    assert_eq!(
        translation::plan(true, Some(En), Some(Ru)),
        Plan::Translate {
            source: En,
            target: Ru
        }
    );
    assert_eq!(
        translation::plan(true, Some(Ru), Some(Ru)),
        Plan::SameLanguage
    );
    assert_eq!(
        translation::plan(true, Some(En), Some(En)),
        Plan::SameLanguage
    );
    assert_eq!(
        translation::plan(false, Some(Ru), Some(En)),
        Plan::Disabled
    );
    assert_eq!(
        translation::plan(true, None, Some(En)),
        Plan::UnknownSpeech
    );
    assert_eq!(
        translation::plan(true, Some(Ru), None),
        Plan::UnknownLayout
    );
    assert_eq!(Plan::Disabled.status(), "disabled");
    assert_eq!(Plan::SameLanguage.status(), "same-language");
}

#[test]
fn languages_come_from_vosk_model_names_and_primary_identifiers() {
    assert_eq!(Language::from_primary(0x0419), Some(Language::Ru));
    assert_eq!(Language::from_primary(0x0409), Some(Language::En));
    assert_eq!(Language::from_primary(0x0407), None);
    assert_eq!(
        translation::model_language(Path::new(r"C:\Models\vosk-model-small-ru-0.22")),
        Some(Language::Ru)
    );
    assert_eq!(
        translation::model_language(Path::new(r"C:\Models\vosk-model-small-en-us-0.15")),
        Some(Language::En)
    );
    assert_eq!(
        translation::model_language(Path::new(r"C:\Models\custom-model-ru-en")),
        None
    );
    assert_eq!(
        translation::model_language(Path::new(r"C:\Models\unknown")),
        None
    );
}

#[test]
fn translation_settings_default_on_and_survive_restart() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.sqlite");
    let changed = {
        let prefs = scribademon::Preferences::open(&path).unwrap();
        let defaults = prefs.translation_settings().unwrap();
        assert!(defaults.enabled);
        assert!(defaults.python.is_empty());
        assert!(defaults.worker.is_empty());
        assert!(defaults.models.is_empty());
        let changed = Settings {
            enabled: false,
            python: "python.exe".into(),
            worker: "worker.py".into(),
            models: "models".into(),
        };
        prefs.set_translation_settings(&changed).unwrap();
        changed
    };
    assert_eq!(
        scribademon::Preferences::open(&path)
            .unwrap()
            .translation_settings()
            .unwrap(),
        changed
    );
}

#[test]
fn translates_with_a_worker_and_keeps_the_source_on_every_failure() {
    let temp = tempfile::tempdir().unwrap();
    let mut translator = fake_worker(temp.path(), temp.path(), Duration::from_secs(20));
    let russian = "Анна не купила 15 книг.";
    let answer = translator.translate(Language::Ru, Language::En, russian);
    assert_eq!(answer.status, "translated");
    assert!(answer.translated);
    assert_eq!(answer.text, format!("TR:{russian}"));
    let english = "Anna did not buy 15 books.";
    let answer = translator.translate(Language::En, Language::Ru, english);
    assert_eq!(answer.status, "translated");
    assert!(answer.translated);
    assert_eq!(answer.text, format!("TR:{english}"));
    for status in [
        "missing",
        "invalid",
        "unsupported",
        "too_long",
        "incomplete",
        "bad_request",
        "garbage",
    ] {
        let source = format!("@{status} source text 15");
        let answer = translator.translate(Language::Ru, Language::En, &source);
        assert!(!answer.translated, "{status}");
        assert_eq!(answer.text, source, "{status}");
        assert_eq!(
            answer.status,
            if status == "garbage" {
                "unavailable"
            } else {
                status
            },
            "{status}"
        );
    }
    let empty = translator.translate(Language::Ru, Language::En, "   ");
    assert_eq!(empty.status, "empty");
    assert!(!empty.translated);
}

#[test]
fn a_broken_or_slow_worker_falls_back_and_the_next_request_recovers() {
    let temp = tempfile::tempdir().unwrap();
    let mut translator = fake_worker(temp.path(), temp.path(), Duration::from_secs(6));
    let answer = translator.translate(Language::Ru, Language::En, "@malformed source");
    assert_eq!(answer.text, "@malformed source");
    assert_eq!(answer.status, "unavailable");
    assert!(!answer.translated);
    let answer = translator.translate(Language::Ru, Language::En, "@crash source");
    assert_eq!(answer.text, "@crash source");
    assert_eq!(answer.status, "unavailable");
    let answer = translator.translate(Language::Ru, Language::En, "after crash");
    assert_eq!(answer.status, "translated");
    assert!(answer.translated);
    let answer = translator.translate(Language::Ru, Language::En, "@hang source");
    assert_eq!(answer.text, "@hang source");
    assert_eq!(answer.status, "unavailable");
    let answer = translator.translate(Language::Ru, Language::En, "after timeout");
    assert_eq!(answer.status, "translated");
    assert!(answer.translated);
}

fn write_models(root: &Path) {
    for pair in ["ru-en", "en-ru"] {
        fs::create_dir_all(root.join(pair)).unwrap();
        fs::write(root.join(pair).join("pytorch_model.bin"), b"weights").unwrap();
    }
}

#[test]
fn resolves_configured_and_automatically_discovered_paths() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    let python = repo
        .join("work")
        .join("mt-env")
        .join("Scripts")
        .join("python.exe");
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    fs::write(&python, b"").unwrap();
    let worker = repo.join("tools").join("translation").join("worker.py");
    fs::create_dir_all(worker.parent().unwrap()).unwrap();
    fs::write(&worker, b"").unwrap();
    let models = repo.join("work").join("cache").join("translation");
    write_models(&models);
    let discovered = translation::resolve(&Settings::default(), Some(&repo), None, None);
    assert!(discovered.available());
    assert_eq!(discovered.python, python);
    assert_eq!(discovered.worker, worker);
    assert_eq!(discovered.models, models);

    let empty = temp.path().join("empty");
    let missing = translation::resolve(&Settings::default(), Some(&empty), None, None);
    assert!(!missing.available());
    assert_eq!(missing.reason, Some("python"));
    let explicit_python = translation::resolve(
        &Settings {
            python: python.display().to_string(),
            ..Settings::default()
        },
        Some(&repo),
        None,
        None,
    );
    assert!(explicit_python.available());
    let missing_worker = translation::resolve(
        &Settings {
            python: python.display().to_string(),
            worker: temp.path().join("absent.py").display().to_string(),
            ..Settings::default()
        },
        Some(&repo),
        None,
        None,
    );
    assert_eq!(missing_worker.reason, Some("worker"));
    let missing_models = translation::resolve(
        &Settings {
            python: python.display().to_string(),
            worker: worker.display().to_string(),
            ..Settings::default()
        },
        None,
        None,
        None,
    );
    assert_eq!(missing_models.reason, Some("models"));

    let bin = temp.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let path_python = bin.join("python.exe");
    fs::write(&path_python, b"").unwrap();
    let from_path = translation::resolve(
        &Settings {
            worker: worker.display().to_string(),
            models: models.display().to_string(),
            ..Settings::default()
        },
        None,
        None,
        Some(bin.as_os_str()),
    );
    assert!(from_path.available());
    assert_eq!(from_path.python, path_python);
}

#[test]
fn giga_environment_gets_the_translation_packages_on_python_path() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    let giga = repo
        .join("work")
        .join("cache")
        .join("giga")
        .join("env")
        .join("Scripts")
        .join("python.exe");
    fs::create_dir_all(giga.parent().unwrap()).unwrap();
    fs::write(&giga, b"").unwrap();
    let packages = repo
        .join("work")
        .join("cache")
        .join("translation")
        .join("packages");
    fs::create_dir_all(packages.join("transformers")).unwrap();
    let worker = repo.join("tools").join("translation").join("worker.py");
    fs::create_dir_all(worker.parent().unwrap()).unwrap();
    fs::write(&worker, b"").unwrap();
    write_models(&repo.join("work").join("cache").join("translation"));
    let resolved = translation::resolve(&Settings::default(), Some(&repo), None, None);
    assert!(resolved.available());
    assert_eq!(resolved.python, giga);
    assert!(resolved
        .env
        .contains(&("PYTHONPATH".into(), packages.into_os_string())));
}

#[test]
#[ignore = "requires local Python with transformers and the OPUS-MT models"]
fn real_worker_translates_both_directions() {
    let python =
        std::env::var_os("SCRIBA_TRANSLATION_PYTHON").expect("set SCRIBA_TRANSLATION_PYTHON");
    let models =
        std::env::var_os("SCRIBA_TRANSLATION_MODELS").expect("set SCRIBA_TRANSLATION_MODELS");
    let worker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tools")
        .join("translation")
        .join("worker.py");
    let mut env = Vec::new();
    if let Some(packages) = std::env::var_os("SCRIBA_TRANSLATION_PYTHONPATH") {
        env.push(("PYTHONPATH".into(), packages));
    }
    let mut translator = Translator::new(TranslatorConfig {
        program: PathBuf::from(python),
        args: vec![worker.into_os_string(), models],
        env,
        timeout: Duration::from_secs(180),
    });
    let answer = translator.translate(Language::Ru, Language::En, "Анна не купила 15 книг.");
    assert_eq!(answer.status, "translated");
    assert!(answer.translated);
    let lower = answer.text.to_lowercase();
    assert!(
        lower.contains("anna")
            && lower.contains("15")
            && (lower.contains("not") || lower.contains("didn't")),
        "{}",
        answer.text
    );
    let answer = translator.translate(Language::En, Language::Ru, "Anna did not buy 15 books.");
    assert_eq!(answer.status, "translated");
    assert!(answer.translated);
    let lower = answer.text.to_lowercase();
    assert!(
        lower.contains("анна") && lower.contains("15") && lower.contains("не"),
        "{}",
        answer.text
    );
}

#[test]
fn missing_translator_and_non_translate_plans_keep_the_source() {
    let temp = tempfile::tempdir().unwrap();
    let mut translator = Translator::new(TranslatorConfig {
        program: temp.path().join("missing-python.exe"),
        args: Vec::new(),
        env: Vec::new(),
        timeout: Duration::from_secs(5),
    });
    let outcome = translation::apply(
        Plan::Translate {
            source: Language::Ru,
            target: Language::En,
        },
        "source text",
        Some(&mut translator),
    );
    assert_eq!(outcome.text, "source text");
    assert_eq!(outcome.status, "unavailable");
    assert!(!outcome.translated);
    let outcome = translation::apply(
        Plan::Translate {
            source: Language::Ru,
            target: Language::En,
        },
        "keep me",
        None,
    );
    assert_eq!(outcome.text, "keep me");
    assert_eq!(outcome.status, "unavailable");
    assert!(!outcome.translated);
    for (plan, status) in [
        (Plan::Disabled, "disabled"),
        (Plan::SameLanguage, "same-language"),
        (Plan::UnknownSpeech, "unknown-language"),
        (Plan::UnknownLayout, "unknown-layout"),
    ] {
        let outcome = translation::apply(plan, "original", None);
        assert_eq!(outcome.text, "original");
        assert_eq!(outcome.status, status);
        assert!(!outcome.translated);
    }
}
