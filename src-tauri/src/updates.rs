//! Update checks against GitHub Releases.
//!
//! The decision layer ([`Version`], [`decide`]) is pure and covered by tests
//! that use mocked release payloads and never touch the network. [`check`]
//! adds a single HTTPS GET on top, and [`download`] / [`run_installer`] run
//! only after the user confirmed the installation in the UI.

use serde::Serialize;
use std::cmp::Ordering;
use std::path::Path;

/// Repository used for release lookups unless `SCRIBADEMON_UPDATE_REPO` overrides it.
pub const DEFAULT_REPO: &str = "DimonQuest/ScribaDemon";
/// Environment variable that overrides [`DEFAULT_REPO`] (`owner/name`).
pub const REPO_ENV: &str = "SCRIBADEMON_UPDATE_REPO";
/// Environment variable holding a read-only token for a private repository.
/// The application never bundles or stores tokens itself.
pub const TOKEN_ENV: &str = "SCRIBADEMON_UPDATE_TOKEN";
/// Upper bound for a GitHub API release payload.
const MAX_RELEASE_BYTES: usize = 4 * 1024 * 1024;
/// Upper bound for a downloaded installer asset.
const MAX_INSTALLER_BYTES: usize = 512 * 1024 * 1024;

// --- Version comparison ----------------------------------------------------

#[derive(Debug, Clone)]
pub struct Version {
    core: Vec<u64>,
    pre: Option<String>,
}

impl Version {
    /// Parses `1.2.3`, `v1.2.3`, `1.2`, `1.0.0-beta.1` and ignores build metadata.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().trim_start_matches(['v', 'V']);
        let without_build = trimmed.split('+').next().unwrap_or("");
        let (core, pre) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre.to_string())),
            None => (without_build, None),
        };
        if core.is_empty() {
            return None;
        }
        let mut parts = Vec::new();
        for part in core.split('.') {
            parts.push(part.parse::<u64>().ok()?);
        }
        Some(Self { core: parts, pre })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let len = self.core.len().max(other.core.len());
        for index in 0..len {
            let left = self.core.get(index).copied().unwrap_or(0);
            let right = other.core.get(index).copied().unwrap_or(0);
            if left != right {
                return left.cmp(&right);
            }
        }
        match (&self.pre, &other.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(left), Some(right)) => compare_prerelease(left, right),
        }
    }
}

/// Compares dot-separated prerelease identifiers using the SemVer rules:
/// numeric identifiers compare as numbers and sort below alphanumeric ones.
fn compare_prerelease(left: &str, right: &str) -> Ordering {
    let mut left = left.split('.');
    let mut right = right.split('.');
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => {
                let order = match (a.parse::<u64>(), b.parse::<u64>()) {
                    (Ok(a), Ok(b)) => a.cmp(&b),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => a.cmp(b),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Version {}

// --- Decision layer --------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Disabled,
    UpToDate,
    UpdateAvailable {
        version: String,
        url: String,
        installer: bool,
    },
    Invalid,
}

/// Fixed machine-readable error codes for updates. The frontend maps these to
/// localized text so no English diagnostics leak into the Russian UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Unauthorized,
    NotFound,
    Http,
    Offline,
    ResponseTooLarge,
    InvalidUrl,
    InvalidResponse,
    InvalidEncoding,
    UnsupportedRelease,
    ConfirmationRequired,
    UntrustedInstaller,
    NotInstaller,
    InsecureUrl,
    Io,
    Shell,
    Internal,
}

/// Result of a check, ready to be sent to the user interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Disabled,
    UpToDate,
    UpdateAvailable {
        version: String,
        url: String,
        installer: bool,
    },
    Offline,
    Error {
        code: ErrorCode,
        #[serde(skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
    },
}

#[derive(Debug, serde::Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, serde::Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// Turns a GitHub release payload into an update decision. Never fails or
/// blocks: malformed payloads yield [`Decision::Invalid`] and disabled checks
/// short-circuit before any parsing happens.
pub fn decide(current: &str, payload: &str, enabled: bool) -> Decision {
    if !enabled {
        return Decision::Disabled;
    }
    let release: Release = match serde_json::from_str(payload) {
        Ok(release) => release,
        Err(_) => return Decision::Invalid,
    };
    // Drafts and prereleases are never offered, matching `/releases/latest`.
    if release.draft || release.prerelease {
        return Decision::UpToDate;
    }
    let current = match Version::parse(current) {
        Some(version) => version,
        None => return Decision::Invalid,
    };
    let latest = match Version::parse(&release.tag_name) {
        Some(version) => version,
        None => return Decision::Invalid,
    };
    if latest <= current {
        return Decision::UpToDate;
    }
    let installer = release.assets.iter().find(|asset| {
        asset.name.to_ascii_lowercase().ends_with(".exe")
            && prepare_install(true, &asset.browser_download_url).is_ok()
    });
    match installer {
        Some(asset) => Decision::UpdateAvailable {
            version: release.tag_name,
            url: asset.browser_download_url.clone(),
            installer: true,
        },
        None if !release.html_url.is_empty() => Decision::UpdateAvailable {
            version: release.tag_name,
            url: release.html_url,
            installer: false,
        },
        None => Decision::Invalid,
    }
}

/// File name used for a downloaded installer, derived from the asset URL.
pub fn installer_file_name(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or("");
    let last = without_query.rsplit('/').next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "ScribaDemon-update.exe".to_string()
    } else {
        cleaned
    }
}

/// Only installer assets hosted on GitHub over HTTPS may be downloaded and
/// started. A release page link is opened in the browser instead.
pub fn is_trusted_installer_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://github.com/") else {
        return false;
    };
    rest.split_once("/releases/download/")
        .is_some_and(|(repo, asset)| !repo.is_empty() && !asset.is_empty())
}

/// Validates the explicit-consent contract before anything is downloaded or
/// started. Returns the sanitized installer file name.
pub fn prepare_install(confirmed: bool, url: &str) -> Result<String, ErrorCode> {
    if !confirmed {
        return Err(ErrorCode::ConfirmationRequired);
    }
    if !is_trusted_installer_url(url) {
        return Err(ErrorCode::UntrustedInstaller);
    }
    let name = installer_file_name(url);
    if !name.to_ascii_lowercase().ends_with(".exe") {
        return Err(ErrorCode::NotInstaller);
    }
    Ok(name)
}

// --- Network layer ---------------------------------------------------------

#[derive(Debug)]
pub enum NetError {
    /// The request never produced a response (offline, DNS, TLS, timeout).
    Offline(String),
    /// The server answered with a non-2xx status.
    Http(u16),
    /// The response could not be used.
    Protocol(ErrorCode),
}

fn net_error_code(error: &NetError) -> ErrorCode {
    match error {
        NetError::Offline(_) => ErrorCode::Offline,
        NetError::Http(401) | NetError::Http(403) => ErrorCode::Unauthorized,
        NetError::Http(404) => ErrorCode::NotFound,
        NetError::Http(_) => ErrorCode::Http,
        NetError::Protocol(code) => *code,
    }
}

/// Turns a transport failure into the status shown in the UI. Being offline is
/// not a failure the user has to act on: the app keeps working normally.
pub fn status_from_error(error: NetError) -> Status {
    match error {
        NetError::Offline(reason) => {
            eprintln!("update check skipped: {reason}");
            Status::Offline
        }
        NetError::Http(401) | NetError::Http(403) => Status::Error {
            code: ErrorCode::Unauthorized,
            status: None,
        },
        NetError::Http(404) => Status::Error {
            code: ErrorCode::NotFound,
            status: None,
        },
        NetError::Http(status) => Status::Error {
            code: ErrorCode::Http,
            status: Some(status),
        },
        NetError::Protocol(code) => Status::Error {
            code,
            status: None,
        },
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}

struct Handle(*mut std::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn parse_url(url: &str) -> Result<(bool, String, u16, String), NetError> {
    let (secure, rest) = if let Some(rest) = url.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err(NetError::Protocol(ErrorCode::InvalidUrl));
    };
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err(NetError::Protocol(ErrorCode::InvalidUrl));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port))
            if !host.is_empty() && !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) =>
        {
            let port = port
                .parse::<u16>()
                .map_err(|_| NetError::Protocol(ErrorCode::InvalidUrl))?;
            (host, port)
        }
        _ => (authority, if secure { 443 } else { 80 }),
    };
    Ok((secure, host.to_string(), port, path.to_string()))
}

/// Plain HTTPS GET through WinHTTP (no extra crates, system TLS). Returns the
/// body for 2xx responses and maps transport problems to [`NetError`].
fn http_get(url: &str, token: Option<&str>, limit: usize) -> Result<Vec<u8>, NetError> {
    use windows_sys::Win32::Networking::WinHttp::*;

    let (secure, host, port, path) = parse_url(url)?;
    unsafe {
        let agent = wide("ScribaDemon/updates");
        let mut session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        ));
        if session.0.is_null() {
            session = Handle(WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            ));
        }
        if session.0.is_null() {
            return Err(NetError::Offline(last_error()));
        }
        // Keep an unreachable server from holding a background worker for the
        // system defaults (up to a minute). The app itself never waits on this.
        WinHttpSetTimeouts(session.0, 5_000, 5_000, 5_000, 8_000);
        let host_w = wide(&host);
        let connect = Handle(WinHttpConnect(session.0, host_w.as_ptr(), port, 0));
        if connect.0.is_null() {
            return Err(NetError::Offline(last_error()));
        }
        let verb = wide("GET");
        let path_w = wide(&path);
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0.is_null() {
            return Err(NetError::Offline(last_error()));
        }
        let mut headers = String::from("Accept: application/vnd.github+json\r\n");
        if let Some(token) = token {
            headers.push_str(&format!("Authorization: Bearer {token}\r\n"));
        }
        let headers_w = wide(&headers);
        if WinHttpSendRequest(
            request.0,
            headers_w.as_ptr(),
            (headers_w.len() - 1) as u32,
            std::ptr::null_mut(),
            0,
            0,
            0,
        ) == 0
        {
            return Err(NetError::Offline(last_error()));
        }
        if WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
            return Err(NetError::Offline(last_error()));
        }
        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut std::ffi::c_void,
            &mut status_len,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(NetError::Offline(last_error()));
        }
        if !(200..300).contains(&status) {
            return Err(NetError::Http(status as u16));
        }
        let mut body = Vec::new();
        loop {
            let mut available: u32 = 0;
            if WinHttpQueryDataAvailable(request.0, &mut available) == 0 {
                return Err(NetError::Offline(last_error()));
            }
            if available == 0 {
                break;
            }
            let mut chunk = vec![0u8; available as usize];
            let mut read: u32 = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut std::ffi::c_void,
                available,
                &mut read,
            ) == 0
            {
                return Err(NetError::Offline(last_error()));
            }
            chunk.truncate(read as usize);
            body.extend_from_slice(&chunk);
            if body.len() > limit {
                return Err(NetError::Protocol(ErrorCode::ResponseTooLarge));
            }
        }
        Ok(body)
    }
}

fn shell_execute(target: &str) -> Result<(), ErrorCode> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let file = wide(target);
    let verb = wide("open");
    let code = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if code.is_null() || code as usize <= 32 {
        Err(ErrorCode::Shell)
    } else {
        Ok(())
    }
}

/// Opens a release page in the default browser (used when no installer asset
/// exists). Only http(s) URLs are accepted.
pub fn open_url(url: &str) -> Result<(), ErrorCode> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(ErrorCode::InvalidUrl);
    }
    shell_execute(url)
}

/// Starts the downloaded installer interactively. NSIS runs its own UI, so the
/// installation is never silent; the user confirmed it in the UI beforehand.
pub fn run_installer(path: &Path) -> Result<(), ErrorCode> {
    shell_execute(&path.to_string_lossy())
}

/// Downloads a release asset to `dest` after the user gave consent.
pub fn download(url: &str, token: Option<&str>, dest: &Path) -> Result<(), ErrorCode> {
    if !url.starts_with("https://") {
        return Err(ErrorCode::InsecureUrl);
    }
    let body = http_get(url, token, MAX_INSTALLER_BYTES).map_err(|error| net_error_code(&error))?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|_| ErrorCode::Io)?;
    }
    std::fs::write(dest, body).map_err(|_| ErrorCode::Io)
}

/// Repository used for the check: [`DEFAULT_REPO`] unless the deployment set
/// [`REPO_ENV`] to a valid `owner/name` pair (used for test releases).
pub fn configured_repo() -> String {
    std::env::var(REPO_ENV)
        .ok()
        .map(|value| value.trim().trim_matches('/').to_string())
        .filter(|value| {
            let mut parts = value.split('/');
            matches!(
                (parts.next(), parts.next(), parts.next()),
                (Some(owner), Some(name), None) if !owner.is_empty() && !name.is_empty()
            )
        })
        .unwrap_or_else(|| DEFAULT_REPO.to_string())
}

/// Read-only token from the environment. It is never persisted or bundled;
/// public releases need none.
pub fn configured_token() -> Option<String> {
    std::env::var(TOKEN_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Full check: decision layer plus one network request. Offline machines get
/// [`Status::Offline`] quickly and the application starts normally either way.
pub fn check(current: &str, enabled: bool) -> Status {
    if !enabled {
        return Status::Disabled;
    }
    let repo = configured_repo();
    let token = configured_token();
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    match http_get(&url, token.as_deref(), MAX_RELEASE_BYTES) {
        Ok(body) => match String::from_utf8(body) {
            Ok(payload) => match decide(current, &payload, true) {
                Decision::Disabled => Status::Disabled,
                Decision::UpToDate => Status::UpToDate,
                Decision::UpdateAvailable {
                    version,
                    url,
                    installer,
                } => Status::UpdateAvailable {
                    version,
                    url,
                    installer,
                },
                Decision::Invalid => Status::Error {
                    code: ErrorCode::UnsupportedRelease,
                    status: None,
                },
            },
            Err(_) => Status::Error {
                code: ErrorCode::InvalidEncoding,
                status: None,
            },
        },
        Err(error) => status_from_error(error),
    }
}
