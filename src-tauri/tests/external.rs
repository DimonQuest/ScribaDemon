//! External API seam tests: request shape, key handling, the local/network
//! boundary and the failure mapping. The transport is injected, so nothing
//! here touches the real network; one case runs the real HTTP client against
//! a loopback mock server.

use scribademon::external::*;
use scribademon::Preferences;
use std::cell::RefCell;

struct Fake {
    requests: RefCell<Vec<Request>>,
    status: u16,
    body: String,
    network_error: bool,
}

impl Fake {
    fn ok(body: &str) -> Self {
        Self {
            requests: RefCell::new(Vec::new()),
            status: 200,
            body: body.to_owned(),
            network_error: false,
        }
    }
}

impl Transport for Fake {
    fn send(&self, request: &Request) -> Result<Response, Failure> {
        self.requests.borrow_mut().push(request.clone());
        if self.network_error {
            return Err(Failure::Network);
        }
        Ok(Response {
            status: self.status,
            body: self.body.clone(),
        })
    }
}

fn external(base: &str, model: &str, key: &str) -> Endpoint {
    Endpoint {
        external: true,
        base_url: base.to_owned(),
        model: model.to_owned(),
        key: key.to_owned(),
    }
}

fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request
        .headers
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn local_configuration_never_calls_the_transport() {
    let endpoint = Endpoint::default();
    let fake = Fake::ok("{}");
    assert_eq!(
        text_call(&endpoint, "system", "text", &fake),
        Err(Failure::Local)
    );
    assert_eq!(
        speech_call(&endpoint, b"wav", None, &fake),
        Err(Failure::Local)
    );
    assert_eq!(probe(&endpoint, &fake), Err(Failure::Local));
    assert!(fake.requests.borrow().is_empty());
    assert_eq!(
        text_answer(Err(Failure::Local), "source"),
        TextAnswer {
            text: "source".to_owned(),
            status: "unavailable",
            translated: false,
        }
    );
}

#[test]
fn chat_request_sends_text_model_and_key_header_only() {
    let endpoint = external("http://127.0.0.1:1234/v1", "gpt-4o-mini", "sk-secret");
    let request = chat_request(&endpoint, "Translate ru to en", "привет");
    assert_eq!(request.method, "POST");
    assert_eq!(request.url, "http://127.0.0.1:1234/v1/chat/completions");
    assert_eq!(header(&request, "Content-Type"), Some("application/json"));
    assert_eq!(
        header(&request, "Authorization"),
        Some("Bearer sk-secret")
    );
    let body = String::from_utf8(request.body.clone()).unwrap();
    assert!(body.contains("gpt-4o-mini"));
    assert!(body.contains("привет"));
    assert!(body.contains("Translate ru to en"));
    // The secret only travels in the header, never in the payload.
    assert!(!body.contains("sk-secret"));
}

#[test]
fn without_a_key_no_authorization_header_is_sent() {
    let endpoint = external("http://localhost:11434/v1", "llama3", "");
    let request = chat_request(&endpoint, "system", "text");
    assert!(header(&request, "Authorization").is_none());
}

#[test]
fn chat_success_and_failure_mapping() {
    let endpoint = external("http://localhost:1234/v1", "m", "k");
    let ok = Fake::ok(r#"{"choices":[{"message":{"content":"hello"}}]}"#);
    assert_eq!(text_call(&endpoint, "s", "t", &ok), Ok("hello".to_owned()));

    let empty = Fake::ok(r#"{"choices":[{"message":{"content":"  "}}]}"#);
    assert_eq!(text_call(&endpoint, "s", "t", &empty), Err(Failure::Response));

    let mut unauthorized = Fake::ok(r#"{"error":"nope"}"#);
    unauthorized.status = 401;
    assert_eq!(text_call(&endpoint, "s", "t", &unauthorized), Err(Failure::Auth));

    let mut server_error = Fake::ok("boom");
    server_error.status = 500;
    assert_eq!(text_call(&endpoint, "s", "t", &server_error), Err(Failure::Status));

    let mut offline = Fake::ok("");
    offline.network_error = true;
    assert_eq!(text_call(&endpoint, "s", "t", &offline), Err(Failure::Network));
}

#[test]
fn failure_codes_never_carry_the_key() {
    let key = "sk-super-secret";
    let endpoint = external("http://localhost:1234/v1", "m", key);
    let mut unauthorized = Fake::ok(&format!("{{\"error\":\"{key}\"}}"));
    unauthorized.status = 401;
    let result = text_call(&endpoint, "s", "t", &unauthorized);
    let answer = text_answer(result.clone(), "source");
    assert!(!answer.status.contains(key));
    assert_eq!(format!("{}", result.unwrap_err()), "external_auth");
    let answer = text_answer(Err(Failure::Network), "source");
    assert_eq!(answer.status, "external_network");
}

#[test]
fn failed_external_translation_keeps_the_source_text() {
    let endpoint = external("http://localhost:1234/v1", "m", "k");
    let mut failing = Fake::ok("unavailable");
    failing.status = 503;
    let original = "исходный текст";
    let answer = text_answer(text_call(&endpoint, "s", original, &failing), original);
    assert_eq!(answer.text, original);
    assert_eq!(answer.status, "external_http");
    assert!(!answer.translated);
    // The configured provider was the only one consulted: no local fallback.
    assert_eq!(failing.requests.borrow().len(), 1);
}

#[test]
fn transcription_request_carries_audio_and_model() {
    let endpoint = external("http://127.0.0.1:1234/v1", "whisper-1", "sk-secret");
    let wav = wav_pcm16(&[0, 8192, -8192], 16_000);
    let request = transcription_request(&endpoint, &wav, Some("ru"));
    assert_eq!(request.url, "http://127.0.0.1:1234/v1/audio/transcriptions");
    let content_type = header(&request, "Content-Type").unwrap();
    assert!(content_type.starts_with("multipart/form-data; boundary="));
    assert_eq!(header(&request, "Authorization"), Some("Bearer sk-secret"));
    let body = String::from_utf8_lossy(&request.body);
    assert!(body.contains("name=\"model\"\r\n\r\nwhisper-1"));
    assert!(body.contains("name=\"language\"\r\n\r\nru"));
    assert!(body.contains("filename=\"audio.wav\""));
    assert!(body.ends_with("--scribademon-boundary--\r\n"));
    // Audio and model only; the key stays in the header.
    assert!(!body.contains("sk-secret"));
    assert!(!body.contains("привет"));
}

#[test]
fn probe_lists_models_over_get() {
    let endpoint = external("http://127.0.0.1:1234/v1", "m", "");
    let request = probe_request(&endpoint);
    assert_eq!(request.method, "GET");
    assert_eq!(request.url, "http://127.0.0.1:1234/v1/models");
    assert!(request.body.is_empty());
    let fake = Fake::ok(r#"{"data":[]}"#);
    assert_eq!(probe(&endpoint, &fake), Ok(()));
    assert_eq!(fake.requests.borrow().len(), 1);
}

#[test]
fn debug_output_redacts_the_key() {
    let endpoint = external("http://localhost:1234/v1", "m", "sk-secret");
    let rendered = format!("{endpoint:?}");
    assert!(!rendered.contains("sk-secret"));
    assert!(rendered.contains("<set>"));
    let settings = Settings {
        translation: endpoint,
        ..Settings::default()
    };
    assert!(!format!("{settings:?}").contains("sk-secret"));
    assert_eq!(settings.external_operations(), vec!["translation"]);
}

#[test]
fn wav_pcm16_has_a_canonical_header() {
    let wav = wav_pcm16(&[0i16; 8], 16_000);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(wav.len(), 44 + 16);
    assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 52);
}

#[test]
fn preferences_store_the_key_protected_and_not_in_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    let key = "sk-plaintext-must-not-appear";
    let settings = Settings {
        speech: Endpoint {
            external: true,
            base_url: "http://127.0.0.1:1234/v1".to_owned(),
            model: "whisper-1".to_owned(),
            key: key.to_owned(),
        },
        ..Settings::default()
    };
    {
        let store = Preferences::open(&path).unwrap();
        store.set_external_settings(&settings).unwrap();
    }
    let raw = std::fs::read(&path).unwrap();
    assert!(
        !String::from_utf8_lossy(&raw).contains(key),
        "the key must not be stored in plaintext"
    );
    let store = Preferences::open(&path).unwrap();
    let loaded = store.external_settings().unwrap();
    assert_eq!(loaded, settings);
    assert_eq!(loaded.speech.key, key);
    assert_eq!(loaded.external_operations(), vec!["speech"]);
    assert_eq!(Settings::default().external_operations(), Vec::<&str>::new());

    // Clearing the key removes the blob instead of keeping a stale secret.
    let mut cleared = loaded;
    cleared.speech.key = String::new();
    store.set_external_settings(&cleared).unwrap();
    assert_eq!(store.external_settings().unwrap().speech.key, "");
}

#[test]
fn http_transport_speaks_to_a_local_mock_server() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn read_request(stream: &mut std::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0u8; 1024];
        let mut expected = None;
        loop {
            if let Some(position) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                let end = position + 4;
                if expected.is_none() {
                    let head = String::from_utf8_lossy(&request[..position]).to_ascii_lowercase();
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .and_then(|value| value.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    expected = Some(end + length);
                }
                if request.len() >= expected.unwrap() {
                    break;
                }
            }
            let count = stream.read(&mut chunk).unwrap();
            if count == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..count]);
        }
        String::from_utf8_lossy(&request).into_owned()
    }

    fn reply(stream: &mut std::net::TcpStream, body: &str) {
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for body in [
            "{\"choices\":[{\"message\":{\"content\":\"ok\"}}]}",
            "{\"data\":[{\"id\":\"local-model\"}]}",
            "{\"text\":\"hello from whisper\"}",
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            seen.push(read_request(&mut stream));
            reply(&mut stream, body);
        }
        seen
    });

    let endpoint = external(&format!("http://{address}/v1"), "m", "sk-secret");
    let text = text_call(&endpoint, "system", "text", &Http).unwrap();
    assert_eq!(text, "ok");
    // A bare server address (LM Studio / Ollama style) is normalized to /v1.
    let bare = Endpoint {
        base_url: normalize_base_url(&format!("http://{address}")),
        ..endpoint.clone()
    };
    assert_eq!(probe(&bare, &Http), Ok(()));
    let wav = wav_pcm16(&[0, 100], 16_000);
    assert_eq!(
        speech_call(&bare, &wav, Some("ru"), &Http),
        Ok("hello from whisper".to_owned())
    );
    let seen = server.join().unwrap();
    assert!(seen[0].starts_with("POST /v1/chat/completions HTTP/1.1"));
    assert!(seen[0]
        .to_ascii_lowercase()
        .contains("authorization: bearer sk-secret"));
    assert!(seen[0].contains("text"));
    assert!(seen[1].starts_with("GET /v1/models HTTP/1.1"));
    assert!(seen[2].starts_with("POST /v1/audio/transcriptions HTTP/1.1"));
    assert!(seen[2].contains("name=\"model\"\r\n\r\nm"));
    assert!(seen[2].contains("name=\"language\"\r\n\r\nru"));
}

#[test]
fn base_url_normalization_adds_v1_only_to_bare_servers() {
    assert_eq!(
        normalize_base_url("http://127.0.0.1:11434"),
        "http://127.0.0.1:11434/v1"
    );
    assert_eq!(
        normalize_base_url("http://127.0.0.1:1234/"),
        "http://127.0.0.1:1234/v1"
    );
    assert_eq!(
        normalize_base_url("http://127.0.0.1:1234/v1/"),
        "http://127.0.0.1:1234/v1"
    );
    assert_eq!(
        normalize_base_url("https://gateway.example/openai/v1/"),
        "https://gateway.example/openai/v1"
    );
}

#[test]
fn settings_input_keeps_replaces_and_clears_the_key_and_validates() {
    let current = Settings {
        speech: Endpoint {
            external: true,
            base_url: "http://localhost:1234/v1".to_owned(),
            model: "old".to_owned(),
            key: "stored-secret".to_owned(),
        },
        ..Settings::default()
    };
    let kept = SettingsInput {
        speech: EndpointInput {
            external: true,
            base_url: "http://127.0.0.1:1234/".to_owned(),
            model: " new-model ".to_owned(),
            key: None,
        },
        ..SettingsInput::default()
    }
    .apply(&current)
    .unwrap();
    assert_eq!(kept.speech.base_url, "http://127.0.0.1:1234/v1");
    assert_eq!(kept.speech.model, "new-model");
    assert_eq!(kept.speech.key, "stored-secret");

    let replaced = SettingsInput {
        speech: EndpointInput {
            external: true,
            base_url: "http://127.0.0.1:1234/v1".to_owned(),
            model: "m".to_owned(),
            key: Some("  fresh-secret  ".to_owned()),
        },
        ..SettingsInput::default()
    }
    .apply(&current)
    .unwrap();
    assert_eq!(replaced.speech.key, "fresh-secret");

    let cleared = SettingsInput {
        speech: EndpointInput {
            external: false,
            base_url: "http://127.0.0.1:1234/v1".to_owned(),
            model: "m".to_owned(),
            key: Some(String::new()),
        },
        ..SettingsInput::default()
    }
    .apply(&current)
    .unwrap();
    assert_eq!(cleared.speech.key, "");
    assert!(!cleared.speech.external);

    let missing_model = SettingsInput {
        speech: EndpointInput {
            external: true,
            base_url: "http://127.0.0.1:1234".to_owned(),
            model: "   ".to_owned(),
            key: None,
        },
        ..SettingsInput::default()
    };
    assert_eq!(missing_model.apply(&current).unwrap_err(), Failure::Config);
}

#[test]
fn invalid_external_configuration_never_reaches_the_transport() {
    let invalid = [
        Endpoint {
            external: true,
            base_url: "ftp://localhost/v1".to_owned(),
            model: "m".to_owned(),
            key: String::new(),
        },
        Endpoint {
            external: true,
            base_url: "http://localhost:1234/v1".to_owned(),
            model: " ".to_owned(),
            key: String::new(),
        },
        Endpoint {
            external: true,
            base_url: "http://".to_owned(),
            model: "m".to_owned(),
            key: String::new(),
        },
        external("http://example.com/v1", "m", "sk-secret"),
        external("http://192.168.1.5/v1", "m", "sk-secret"),
        external("http://127.0.0.1.evil.test/v1", "m", "sk-secret"),
        external("http://localhost.evil.test/v1", "m", "sk-secret"),
        external("http://[::1].evil.test/v1", "m", "sk-secret"),
        external("http://user@127.0.0.1/v1", "m", "sk-secret"),
        external("https://user@gateway.example/v1", "m", "sk-secret"),
    ];
    for endpoint in invalid {
        let fake = Fake::ok("{}");
        assert_eq!(
            text_call(&endpoint, "system", "text", &fake),
            Err(Failure::Config),
            "address {} must be rejected",
            endpoint.base_url
        );
        assert_eq!(
            speech_call(&endpoint, b"wav", None, &fake),
            Err(Failure::Config)
        );
        assert_eq!(probe(&endpoint, &fake), Err(Failure::Config));
        assert!(fake.requests.borrow().is_empty());
        assert_eq!(Failure::Config.code(), "external_config");
    }
}

#[test]
fn plain_http_is_allowed_only_on_loopback_hosts() {
    for base in [
        "http://127.0.0.1:1234/v1",
        "http://localhost:11434/v1",
        "http://[::1]:1234/v1",
        "https://gateway.example/openai/v1",
    ] {
        let endpoint = external(base, "m", "sk-secret");
        assert_eq!(validate_endpoint(&endpoint), Ok(()), "{base} must be valid");
    }
    for base in [
        "http://example.com/v1",
        "http://10.0.0.1/v1",
        "http://localhost:1234.evil/v1",
        "http://[::2]:1234/v1",
        "http://127.0.0.1@evil.test/v1",
    ] {
        let endpoint = external(base, "m", "sk-secret");
        assert_eq!(
            validate_endpoint(&endpoint),
            Err(Failure::Config),
            "{base} must be rejected"
        );
    }
    // A plain-HTTP remote configuration is also rejected when saving settings.
    let input = SettingsInput {
        translation: EndpointInput {
            external: true,
            base_url: "http://gateway.example/v1".to_owned(),
            model: "m".to_owned(),
            key: Some("sk-secret".to_owned()),
        },
        ..SettingsInput::default()
    };
    assert_eq!(
        input.apply(&Settings::default()),
        Err(Failure::Config)
    );
}

#[test]
fn frontend_state_never_serializes_the_key() {
    let settings = Settings {
        speech: Endpoint {
            external: true,
            base_url: "http://127.0.0.1:1234/v1".to_owned(),
            model: "whisper-1".to_owned(),
            key: "sk-hidden-secret".to_owned(),
        },
        translation: Endpoint {
            external: false,
            base_url: String::new(),
            model: String::new(),
            key: "sk-another-secret".to_owned(),
        },
        ..Settings::default()
    };
    let json = serde_json::to_string(&StateView::from(&settings)).unwrap();
    assert!(!json.contains("sk-hidden-secret"));
    assert!(!json.contains("sk-another-secret"));
    assert!(!json.contains("\"key\""));
    assert!(json.contains("\"has_key\":true"));
    assert!(json.contains("\"has_key\":false"));
}

#[test]
fn speech_call_reads_the_transcript_and_maps_failures() {
    let endpoint = external("http://127.0.0.1:1234/v1", "whisper-1", "sk-secret");
    let ok = Fake::ok(r#"{"text":" hello "}"#);
    assert_eq!(
        speech_call(&endpoint, b"wav", Some("ru"), &ok),
        Ok(" hello ".to_owned())
    );
    assert!(ok.requests.borrow()[0]
        .body
        .windows(4)
        .any(|window| window == b"ru\r\n"));

    let empty = Fake::ok(r#"{"text":"   "}"#);
    assert_eq!(
        speech_call(&endpoint, b"wav", None, &empty),
        Err(Failure::Response)
    );

    let mut unauthorized = Fake::ok("{}");
    unauthorized.status = 403;
    assert_eq!(
        speech_call(&endpoint, b"wav", None, &unauthorized),
        Err(Failure::Auth)
    );
}
