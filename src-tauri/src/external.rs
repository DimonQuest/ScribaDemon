//! External API providers: an independent per-operation choice between
//! local processing and an external OpenAI-compatible service.
//!
//! Supported operations and endpoints (the whole protocol surface):
//!
//! - speech recognition  -> `POST {base}/audio/transcriptions` (multipart,
//!   OpenAI-compatible; LM Studio and Ollama expose it through `/v1`)
//! - translation         -> `POST {base}/chat/completions` (text only)
//! - text enhancement    -> `POST {base}/chat/completions` (text only)
//! - probe               -> `GET  {base}/models`
//!
//! The base URL must include the API version prefix for OpenAI-compatible
//! servers (for example `http://127.0.0.1:1234/v1`). The key is only ever
//! sent as an `Authorization: Bearer …` header; it is never written to a
//! request body, a log line or an error message.

use serde::{Deserialize, Serialize};
use std::fmt;

/// The three independently switchable operations.
pub const OPERATIONS: [&str; 3] = ["speech", "translation", "enhance"];

#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// `false` keeps the operation on local processing; no request is built.
    pub external: bool,
    pub base_url: String,
    pub model: String,
    /// Secret; never persisted in plaintext and never printed.
    pub key: String,
}

impl Default for Endpoint {
    fn default() -> Self {
        Self {
            external: false,
            base_url: String::new(),
            model: String::new(),
            key: String::new(),
        }
    }
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Endpoint")
            .field("external", &self.external)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("key", &if self.key.is_empty() { "<none>" } else { "<set>" })
            .finish()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub speech: Endpoint,
    pub translation: Endpoint,
    pub enhance: Endpoint,
}

impl Settings {
    pub fn get(&self, operation: &str) -> Option<&Endpoint> {
        match operation {
            "speech" => Some(&self.speech),
            "translation" => Some(&self.translation),
            "enhance" => Some(&self.enhance),
            _ => None,
        }
    }

    /// Any operation that leaves the computer; drives the usage indicator.
    pub fn external_operations(&self) -> Vec<&'static str> {
        OPERATIONS
            .iter()
            .copied()
            .filter(|op| self.get(op).is_some_and(|endpoint| endpoint.external))
            .collect()
    }

    pub fn validate(&self) -> Result<(), Failure> {
        for operation in OPERATIONS {
            if let Some(endpoint) = self.get(operation) {
                validate_endpoint(endpoint)?;
            }
        }
        Ok(())
    }
}

/// The settings payload accepted from the frontend. A missing key keeps the
/// stored one; `Some("")` clears it; any other value replaces it. The key is
/// never accepted back into a state view.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct EndpointInput {
    pub external: bool,
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct SettingsInput {
    pub speech: EndpointInput,
    pub translation: EndpointInput,
    pub enhance: EndpointInput,
}

/// Merge a frontend edit with the stored secret and normalize the address.
pub fn merge_endpoint(current: &Endpoint, input: EndpointInput) -> Endpoint {
    let key = match input.key {
        Some(key) => key.trim().to_owned(),
        None => current.key.clone(),
    };
    Endpoint {
        external: input.external,
        base_url: normalize_base_url(&input.base_url),
        model: input.model.trim().to_owned(),
        key,
    }
}

impl SettingsInput {
    /// Merge every operation and reject an enabled endpoint with a missing
    /// address or model before anything is persisted.
    pub fn apply(self, current: &Settings) -> Result<Settings, Failure> {
        let next = Settings {
            speech: merge_endpoint(&current.speech, self.speech),
            translation: merge_endpoint(&current.translation, self.translation),
            enhance: merge_endpoint(&current.enhance, self.enhance),
        };
        next.validate()?;
        Ok(next)
    }
}

/// The safe view returned to the frontend: whether a key exists, never the key.
#[derive(Serialize)]
pub struct EndpointView {
    pub external: bool,
    pub base_url: String,
    pub model: String,
    pub has_key: bool,
}

impl From<&Endpoint> for EndpointView {
    fn from(endpoint: &Endpoint) -> Self {
        Self {
            external: endpoint.external,
            base_url: endpoint.base_url.clone(),
            model: endpoint.model.clone(),
            has_key: !endpoint.key.is_empty(),
        }
    }
}

#[derive(Serialize)]
pub struct StateView {
    pub speech: EndpointView,
    pub translation: EndpointView,
    pub enhance: EndpointView,
}

impl From<&Settings> for StateView {
    fn from(settings: &Settings) -> Self {
        Self {
            speech: EndpointView::from(&settings.speech),
            translation: EndpointView::from(&settings.translation),
            enhance: EndpointView::from(&settings.enhance),
        }
    }
}

/// Why an external call failed. The rendered form is a fixed code, so a
/// secret or a response body can never leak into logs or the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The operation is configured for local processing: no network at all.
    Local,
    /// The external endpoint is enabled but its address or model is invalid.
    Config,
    Network,
    Auth,
    Status,
    Response,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Config => "external_config",
            Self::Network => "external_network",
            Self::Auth => "external_auth",
            Self::Status => "external_http",
            Self::Response => "external_response",
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// The request intentionally has no `Debug` implementation: its headers carry
/// the API key and must never be rendered into a log or an error.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

/// The injectable transport seam; tests substitute a recording fake and the
/// production code uses [`Http`]. No test ever reaches the real network.
pub trait Transport {
    fn send(&self, request: &Request) -> Result<Response, Failure>;
}

#[derive(Default)]
pub struct Http;

impl Transport for Http {
    fn send(&self, request: &Request) -> Result<Response, Failure> {
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(60))
            .build();
        let call = |req: ureq::Request| -> Result<Response, Failure> {
            let req = request
                .headers
                .iter()
                .fold(req, |req, (name, value)| req.set(name, value));
            match if request.method == "GET" {
                req.call()
            } else {
                req.send_bytes(&request.body)
            } {
                Ok(response) => {
                    let status = response.status();
                    Ok(Response {
                        status,
                        body: response.into_string().unwrap_or_default(),
                    })
                }
                Err(ureq::Error::Status(status, response)) => Ok(Response {
                    status,
                    body: response.into_string().unwrap_or_default(),
                }),
                Err(_) => Err(Failure::Network),
            }
        };
        match request.method {
            "GET" => call(agent.get(&request.url)),
            _ => call(agent.post(&request.url)),
        }
    }
}

/// A bare server address such as `http://127.0.0.1:11434` or
/// `http://127.0.0.1:1234` gets the `/v1` prefix used by the OpenAI-compatible
/// surface of Ollama and LM Studio. An address that already has a path is kept
/// as entered.
pub fn normalize_base_url(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    let authority = trimmed.find("://").map(|index| index + 3);
    match authority {
        Some(start) if !trimmed[start..].contains('/') => format!("{trimmed}/v1"),
        _ => trimmed.to_owned(),
    }
}

/// Whether an `http://` address points only at this computer. Plain HTTP is
/// never allowed for a remote host because it would expose the bearer key,
/// audio and text in transit.
fn is_loopback_http(base: &str) -> bool {
    let Some(rest) = base.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = if let Some(rest) = authority.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return false;
        };
        let host = &rest[..end];
        let tail = &rest[end + 1..];
        if !tail.is_empty() {
            let Some(port) = tail.strip_prefix(':') else {
                return false;
            };
            if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
                return false;
            }
        }
        host == "::1"
    } else {
        let host = authority
            .rsplit_once(':')
            .filter(|(_, port)| {
                !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
            })
            .map(|(host, _)| host)
            .unwrap_or(authority);
        host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
    };
    host
}

/// Validate an endpoint that is about to leave the computer. A local endpoint
/// is always valid; an external one needs an `https://` address (plain
/// `http://` is accepted only for loopback hosts) and a model. The key is
/// optional because LM Studio and Ollama run without one.
pub fn validate_endpoint(endpoint: &Endpoint) -> Result<(), Failure> {
    if !endpoint.external {
        return Ok(());
    }
    let base = endpoint.base_url.trim();
    let valid_scheme = if base.starts_with("https://") {
        base.split("://").nth(1).is_some_and(|rest| {
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            !authority.is_empty() && !authority.contains('@')
        })
    } else if base.starts_with("http://") {
        is_loopback_http(base)
    } else {
        false
    };
    if !valid_scheme || base.chars().any(char::is_whitespace) {
        return Err(Failure::Config);
    }
    if endpoint.model.trim().is_empty() {
        return Err(Failure::Config);
    }
    Ok(())
}

fn endpoint_url(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// Bearer header only when a key is configured; local servers (LM Studio,
/// Ollama) normally run without one.
fn authorization(key: &str) -> Vec<(String, String)> {
    if key.is_empty() {
        Vec::new()
    } else {
        vec![("Authorization".to_owned(), format!("Bearer {key}"))]
    }
}

#[derive(Serialize)]
struct ChatBody<'a> {
    model: &'a str,
    messages: [ChatMessage<'a>; 2],
    temperature: f32,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

/// `POST {base}/chat/completions` with the source text as the user message.
pub fn chat_request(endpoint: &Endpoint, system: &str, user: &str) -> Request {
    let body = ChatBody {
        model: &endpoint.model,
        messages: [
            ChatMessage {
                role: "system",
                content: system,
            },
            ChatMessage {
                role: "user",
                content: user,
            },
        ],
        temperature: 0.0,
    };
    let mut headers = vec![("Content-Type".to_owned(), "application/json".to_owned())];
    headers.extend(authorization(&endpoint.key));
    Request {
        method: "POST",
        url: endpoint_url(&endpoint.base_url, "chat/completions"),
        headers,
        body: serde_json::to_vec(&body).unwrap_or_default(),
    }
}

/// `POST {base}/audio/transcriptions`: the audio bytes and the model name,
/// nothing else about the recording.
pub fn transcription_request(endpoint: &Endpoint, wav: &[u8], language: Option<&str>) -> Request {
    const BOUNDARY: &str = "scribademon-boundary";
    let mut body = Vec::new();
    let field = |body: &mut Vec<u8>, name: &str, value: &str| {
        body.extend_from_slice(format!("--{BOUNDARY}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(value.as_bytes());
        body.extend_from_slice(b"\r\n");
    };
    field(&mut body, "model", &endpoint.model);
    if let Some(language) = language {
        field(&mut body, "language", language);
    }
    body.extend_from_slice(format!("--{BOUNDARY}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: audio/wav\r\n\r\n");
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let mut headers = vec![(
        "Content-Type".to_owned(),
        format!("multipart/form-data; boundary={BOUNDARY}"),
    )];
    headers.extend(authorization(&endpoint.key));
    Request {
        method: "POST",
        url: endpoint_url(&endpoint.base_url, "audio/transcriptions"),
        headers,
        body,
    }
}

/// `GET {base}/models`: the connection probe shared by all operations.
pub fn probe_request(endpoint: &Endpoint) -> Request {
    let mut headers = authorization(&endpoint.key);
    headers.push(("Accept".to_owned(), "application/json".to_owned()));
    Request {
        method: "GET",
        url: endpoint_url(&endpoint.base_url, "models"),
        headers,
        body: Vec::new(),
    }
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
}

#[derive(Deserialize)]
struct TranscriptionResponse {
    text: Option<String>,
}

fn checked(endpoint: &Endpoint, transport: &dyn Transport, request: Request) -> Result<String, Failure> {
    if !endpoint.external {
        // Local configuration must never touch the network.
        return Err(Failure::Local);
    }
    validate_endpoint(endpoint)?;
    let response = transport.send(&request)?;
    match response.status {
        200..=299 => {}
        401 | 403 => return Err(Failure::Auth),
        _ => return Err(Failure::Status),
    }
    Ok(response.body)
}

/// Chat completion for a text-only operation (translation, enhancement).
/// Returns `Err(Failure::Local)` without calling the transport when the
/// operation is configured for local processing.
pub fn text_call(
    endpoint: &Endpoint,
    system: &str,
    user: &str,
    transport: &dyn Transport,
) -> Result<String, Failure> {
    let body = checked(endpoint, transport, chat_request(endpoint, system, user))?;
    serde_json::from_str::<ChatResponse>(&body)
        .ok()
        .and_then(|parsed| parsed.choices.into_iter().next())
        .and_then(|choice| choice.message.content)
        .filter(|text| !text.trim().is_empty())
        .ok_or(Failure::Response)
}

/// Speech recognition: audio in, text out.
pub fn speech_call(
    endpoint: &Endpoint,
    wav: &[u8],
    language: Option<&str>,
    transport: &dyn Transport,
) -> Result<String, Failure> {
    let body = checked(
        endpoint,
        transport,
        transcription_request(endpoint, wav, language),
    )?;
    serde_json::from_str::<TranscriptionResponse>(&body)
        .ok()
        .and_then(|parsed| parsed.text)
        .filter(|text| !text.trim().is_empty())
        .ok_or(Failure::Response)
}

pub fn probe(endpoint: &Endpoint, transport: &dyn Transport) -> Result<(), Failure> {
    checked(endpoint, transport, probe_request(endpoint))?;
    Ok(())
}

/// Result of an external text operation, whether it succeeded or kept the
/// source text. A failed external call keeps the source: there is no path back
/// to local processing once the external provider was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextAnswer {
    pub text: String,
    pub status: &'static str,
    pub translated: bool,
}

pub fn text_answer(result: Result<String, Failure>, original: &str) -> TextAnswer {
    match result {
        Ok(text) => TextAnswer {
            text,
            status: "translated",
            translated: true,
        },
        Err(failure) if failure == Failure::Local => TextAnswer {
            text: original.to_owned(),
            status: "unavailable",
            translated: false,
        },
        Err(failure) => TextAnswer {
            text: original.to_owned(),
            status: failure.code(),
            translated: false,
        },
    }
}

/// 16 kHz mono PCM16 WAV, the shape the transcription endpoints accept.
pub fn wav_pcm16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}
