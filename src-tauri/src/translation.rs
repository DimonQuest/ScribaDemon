//! Local translation policy and the JSON-lines worker boundary.
//!
//! The translator runs as an external process (see `tools/translation/worker.py`)
//! so the application keeps its offline guarantees. This module contains the
//! deterministic pieces: language selection, the direction plan, and the
//! process protocol.

use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Ru,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
        }
    }

    /// Map a Windows primary language identifier (the low word of an HKL).
    pub fn from_primary(id: u16) -> Option<Self> {
        match id & 0x03ff {
            0x19 => Some(Self::Ru),
            0x09 => Some(Self::En),
            _ => None,
        }
    }

    /// Read a language from a Vosk model folder name such as
    /// `vosk-model-small-ru-0.22`. Ambiguous or unknown names are rejected.
    pub fn from_name(name: &str) -> Option<Self> {
        let mut found = None;
        for token in name.split(|character: char| !character.is_ascii_alphanumeric()) {
            let language = match token.to_ascii_lowercase().as_str() {
                "ru" | "rus" | "russian" => Some(Self::Ru),
                "en" | "eng" | "english" => Some(Self::En),
                _ => None,
            };
            if let Some(language) = language {
                if found.is_some_and(|known| known != language) {
                    return None;
                }
                found = Some(language);
            }
        }
        found
    }
}

/// The selected Vosk model determines the speech language.
pub fn model_language(folder: &Path) -> Option<Language> {
    folder
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(Language::from_name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Translate {
        source: Language,
        target: Language,
    },
    Disabled,
    SameLanguage,
    UnknownSpeech,
    UnknownLayout,
}

impl Plan {
    pub fn status(self) -> &'static str {
        match self {
            Self::Translate { .. } => "translated",
            Self::Disabled => "disabled",
            Self::SameLanguage => "same-language",
            Self::UnknownSpeech => "unknown-language",
            Self::UnknownLayout => "unknown-layout",
        }
    }
}

/// Choose the output language for the current speech language and field layout.
pub fn plan(enabled: bool, speech: Option<Language>, layout: Option<Language>) -> Plan {
    if !enabled {
        return Plan::Disabled;
    }
    let Some(speech) = speech else {
        return Plan::UnknownSpeech;
    };
    let Some(layout) = layout else {
        return Plan::UnknownLayout;
    };
    if speech == layout {
        Plan::SameLanguage
    } else {
        Plan::Translate {
            source: speech,
            target: layout,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub enabled: bool,
    pub python: String,
    pub worker: String,
    pub models: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            python: String::new(),
            worker: String::new(),
            models: String::new(),
        }
    }
}

/// Everything needed to start the worker process.
#[derive(Clone, Debug)]
pub struct TranslatorConfig {
    pub program: std::path::PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub timeout: Duration,
}

/// Text to deliver for a translation plan. Only the `translated` status with
/// non-empty text may replace the source transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub text: String,
    pub status: &'static str,
    pub translated: bool,
}

pub fn apply(plan: Plan, text: &str, translator: Option<&mut Translator>) -> Outcome {
    match plan {
        Plan::Translate { source, target } => match translator {
            Some(translator) => {
                let answer = translator.translate(source, target, text);
                Outcome {
                    text: answer.text,
                    status: answer.status,
                    translated: answer.translated,
                }
            }
            None => Outcome {
                text: text.to_owned(),
                status: "unavailable",
                translated: false,
            },
        },
        _ => Outcome {
            text: text.to_owned(),
            status: plan.status(),
            translated: false,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub status: &'static str,
    pub translated: bool,
}

fn known_status(status: &str) -> &'static str {
    match status {
        "translated" => "translated",
        "missing" => "missing",
        "invalid" => "invalid",
        "unsupported" => "unsupported",
        "empty" => "empty",
        "too_long" => "too_long",
        "incomplete" => "incomplete",
        "bad_request" => "bad_request",
        _ => "unavailable",
    }
}

struct Running {
    child: Child,
    stdin: ChildStdin,
    stdout: Option<BufReader<ChildStdout>>,
}

/// Keeps one worker process alive so a warmed model answers quickly.
pub struct Translator {
    config: TranslatorConfig,
    running: Option<Running>,
}

impl Translator {
    pub fn new(config: TranslatorConfig) -> Self {
        Self {
            config,
            running: None,
        }
    }

    fn stop(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.stdout.take();
            drop(running.stdin);
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }

    fn start(&mut self) -> Result<(), &'static str> {
        self.stop();
        let mut command = Command::new(&self.config.program);
        command
            .args(&self.config.args)
            .envs(
                self.config
                    .env
                    .iter()
                    .map(|(key, value)| (key, value)),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|_| "unavailable")?;
        let stdin = child.stdin.take().ok_or("unavailable")?;
        let stdout = child.stdout.take().ok_or("unavailable")?;
        self.running = Some(Running {
            child,
            stdin,
            stdout: Some(BufReader::new(stdout)),
        });
        Ok(())
    }

    pub fn translate(&mut self, source: Language, target: Language, text: &str) -> Answer {
        let fallback = |status: &'static str| Answer {
            text: text.to_owned(),
            status,
            translated: false,
        };
        if text.trim().is_empty() {
            return fallback("empty");
        }
        if self.running.is_none() && self.start().is_err() {
            return fallback("unavailable");
        }
        #[derive(Serialize)]
        struct Request<'a> {
            source: &'a str,
            target: &'a str,
            text: &'a str,
        }
        let Ok(line) = serde_json::to_string(&Request {
            source: source.code(),
            target: target.code(),
            text,
        }) else {
            return fallback("unavailable");
        };
        let Some(running) = self.running.as_mut() else {
            return fallback("unavailable");
        };
        if running
            .stdin
            .write_all(line.as_bytes())
            .and_then(|_| running.stdin.write_all(b"\n"))
            .and_then(|_| running.stdin.flush())
            .is_err()
        {
            self.stop();
            return fallback("unavailable");
        }
        let Some(stdout) = self.running.as_mut().and_then(|running| running.stdout.take()) else {
            self.stop();
            return fallback("unavailable");
        };
        let (send, receive) = mpsc::channel();
        let reader = thread::spawn(move || {
            let mut reader = stdout;
            let mut line = String::new();
            let result = reader.read_line(&mut line);
            let _ = send.send((result, line, reader));
        });
        match receive.recv_timeout(self.config.timeout) {
            Ok((Ok(count), line, reader)) => {
                if let Some(running) = self.running.as_mut() {
                    running.stdout = Some(reader);
                }
                if count == 0 {
                    self.stop();
                    return fallback("unavailable");
                }
                #[derive(Deserialize)]
                struct Response {
                    text: Option<String>,
                    status: Option<String>,
                }
                let Ok(response) = serde_json::from_str::<Response>(&line) else {
                    return fallback("unavailable");
                };
                let status = response
                    .status
                    .as_deref()
                    .map(known_status)
                    .unwrap_or("unavailable");
                match response.text {
                    Some(translated) if status == "translated" && !translated.trim().is_empty() => {
                        Answer {
                            text: translated,
                            status,
                            translated: true,
                        }
                    }
                    _ => fallback(if status == "translated" {
                        "unavailable"
                    } else {
                        status
                    }),
                }
            }
            Ok((Err(_), _, _)) => {
                self.stop();
                fallback("unavailable")
            }
            Err(_) => {
                self.stop();
                let _ = reader.join();
                fallback("unavailable")
            }
        }
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        self.stop();
    }
}
