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
        ("source".to_owned(), "unavailable", false)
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
    let (_, status, _) = text_answer(result.clone(), "source");
    assert!(!status.contains(key));
    assert_eq!(format!("{}", result.unwrap_err()), "external_auth");
    let (_, status, _) = text_answer(Err(Failure::Network), "source");
    assert_eq!(status, "external_network");
}

#[test]
fn failed_external_translation_keeps_the_source_text() {
    let endpoint = external("http://localhost:1234/v1", "m", "k");
    let mut failing = Fake::ok("unavailable");
    failing.status = 503;
    let original = "исходный текст";
    let (text, status, translated) =
        text_answer(text_call(&endpoint, "s", original, &failing), original);
    assert_eq!(text, original);
    assert_eq!(status, "external_http");
    assert!(!translated);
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

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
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
        let body = "{\"choices\":[{\"message\":{\"content\":\"ok\"}}]}";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        String::from_utf8_lossy(&request).into_owned()
    });

    let endpoint = external(&format!("http://{address}/v1"), "m", "sk-secret");
    let text = text_call(&endpoint, "system", "text", &Http).unwrap();
    assert_eq!(text, "ok");
    let request = server.join().unwrap();
    assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
    assert!(request.to_ascii_lowercase().contains("authorization: bearer sk-secret"));
    assert!(request.contains("text"));
}
