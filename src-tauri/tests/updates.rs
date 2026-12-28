use scribademon::updates::{
    check, decide, installer_file_name, is_trusted_installer_url, prepare_install,
    status_from_error, Decision, ErrorCode, NetError, Status, Version,
};
use scribademon::Preferences;

// --- Version comparison ----------------------------------------------------

#[test]
fn versions_compare_numerically_not_lexically() {
    assert!(Version::parse("0.10.0").unwrap() > Version::parse("0.9.0").unwrap());
    assert!(Version::parse("1.2.3").unwrap() > Version::parse("1.2.2").unwrap());
    assert!(Version::parse("2.0.0").unwrap() > Version::parse("1.9.9").unwrap());
    assert_eq!(
        Version::parse("1.2.3").unwrap(),
        Version::parse("1.2.3").unwrap()
    );
}

#[test]
fn versions_accept_v_prefix_missing_parts_and_prerelease() {
    assert_eq!(
        Version::parse("v1.2.3").unwrap(),
        Version::parse("1.2.3").unwrap()
    );
    assert_eq!(
        Version::parse("1.2").unwrap(),
        Version::parse("1.2.0").unwrap()
    );
    assert!(Version::parse("1.0.0-beta.1").unwrap() < Version::parse("1.0.0").unwrap());
    assert!(Version::parse("not-a-version").is_none());
    assert!(Version::parse("").is_none());
}

#[test]
fn prerelease_identifiers_follow_semver_numeric_rules() {
    assert!(Version::parse("1.0.0-beta.2").unwrap() < Version::parse("1.0.0-beta.10").unwrap());
    assert!(Version::parse("1.0.0-alpha").unwrap() < Version::parse("1.0.0-alpha.1").unwrap());
    assert!(Version::parse("1.0.0-1").unwrap() < Version::parse("1.0.0-alpha").unwrap());
    assert_eq!(
        Version::parse("1.0.0+build.5").unwrap(),
        Version::parse("1.0.0").unwrap()
    );
}

// --- Decision logic on mocked GitHub release payloads (no network) ---------

const NEWER: &str = r#"{
  "tag_name": "v0.2.0",
  "draft": false,
  "prerelease": false,
  "html_url": "https://github.com/DimonQuest/ScribaDemon/releases/tag/v0.2.0",
  "assets": [
    {"name": "ScribaDemon_0.2.0_x64-setup.exe",
     "browser_download_url": "https://github.com/DimonQuest/ScribaDemon/releases/download/v0.2.0/ScribaDemon_0.2.0_x64-setup.exe"}
  ]
}"#;

#[test]
fn newer_release_offers_the_installer_asset() {
    let decision = decide("0.1.0", NEWER, true);
    assert_eq!(
        decision,
        Decision::UpdateAvailable {
            version: "v0.2.0".into(),
            url: "https://github.com/DimonQuest/ScribaDemon/releases/download/v0.2.0/ScribaDemon_0.2.0_x64-setup.exe".into(),
            installer: true,
        }
    );
}

#[test]
fn disabled_checks_never_offer_an_update() {
    assert_eq!(decide("0.1.0", NEWER, false), Decision::Disabled);
}

#[test]
fn same_or_older_release_reports_up_to_date() {
    assert_eq!(decide("0.2.0", NEWER, true), Decision::UpToDate);
    assert_eq!(decide("0.3.0", NEWER, true), Decision::UpToDate);
}

#[test]
fn drafts_and_prereleases_are_never_offered() {
    let draft = r#"{"tag_name":"v9.0.0","draft":true,"prerelease":false,"html_url":"https://example.test/r","assets":[]}"#;
    let pre = r#"{"tag_name":"v9.0.0","draft":false,"prerelease":true,"html_url":"https://example.test/r","assets":[]}"#;
    assert_eq!(decide("0.1.0", draft, true), Decision::UpToDate);
    assert_eq!(decide("0.1.0", pre, true), Decision::UpToDate);
}

#[test]
fn release_without_installer_asset_falls_back_to_the_release_page() {
    let payload = r#"{
      "tag_name": "v0.2.0",
      "html_url": "https://github.com/DimonQuest/ScribaDemon/releases/tag/v0.2.0",
      "assets": []
    }"#;
    assert_eq!(
        decide("0.1.0", payload, true),
        Decision::UpdateAvailable {
            version: "v0.2.0".into(),
            url: "https://github.com/DimonQuest/ScribaDemon/releases/tag/v0.2.0".into(),
            installer: false,
        }
    );
}

#[test]
fn an_executable_outside_github_releases_is_not_offered_for_installation() {
    let payload = r#"{
      "tag_name": "v0.2.0",
      "html_url": "https://github.com/DimonQuest/ScribaDemon/releases/tag/v0.2.0",
      "assets": [
        {"name": "ScribaDemon_0.2.0_x64-setup.exe",
         "browser_download_url": "https://example.test/ScribaDemon_0.2.0_x64-setup.exe"}
      ]
    }"#;
    assert_eq!(
        decide("0.1.0", payload, true),
        Decision::UpdateAvailable {
            version: "v0.2.0".into(),
            url: "https://github.com/DimonQuest/ScribaDemon/releases/tag/v0.2.0".into(),
            installer: false,
        }
    );
}

#[test]
fn malformed_or_unparseable_payloads_are_rejected() {
    assert_eq!(decide("0.1.0", "not json at all", true), Decision::Invalid);
    assert_eq!(decide("0.1.0", "{}", true), Decision::Invalid);
    assert_eq!(
        decide(
            "0.1.0",
            r#"{"tag_name":"latest","html_url":"x","assets":[]}"#,
            true
        ),
        Decision::Invalid
    );
    assert_eq!(decide("bogus-version", NEWER, true), Decision::Invalid);
}

// --- Serialization and installer safety -----------------------------------

#[test]
fn status_json_matches_the_about_page_contract() {
    let available = Status::UpdateAvailable {
        version: "v0.2.0".into(),
        url: "https://github.com/o/r/releases/download/v0.2.0/setup.exe".into(),
        installer: true,
    };
    assert_eq!(
        serde_json::to_value(&available).unwrap(),
        serde_json::json!({
            "state": "update_available",
            "version": "v0.2.0",
            "url": "https://github.com/o/r/releases/download/v0.2.0/setup.exe",
            "installer": true
        })
    );
    assert_eq!(
        serde_json::to_value(Status::Offline).unwrap(),
        serde_json::json!({"state": "offline"})
    );
    assert_eq!(
        serde_json::to_value(Status::Disabled).unwrap(),
        serde_json::json!({"state": "disabled"})
    );
    assert_eq!(
        serde_json::to_value(Status::UpToDate).unwrap(),
        serde_json::json!({"state": "up_to_date"})
    );
    assert_eq!(
        serde_json::to_value(Status::Error {
            code: ErrorCode::Unauthorized,
            status: None,
        })
        .unwrap(),
        serde_json::json!({"state": "error", "code": "unauthorized"})
    );
    assert_eq!(
        serde_json::to_value(Status::Error {
            code: ErrorCode::Http,
            status: Some(500),
        })
        .unwrap(),
        serde_json::json!({"state": "error", "code": "http", "status": 500})
    );
}

#[test]
fn installers_may_only_be_downloaded_from_github_release_assets() {
    assert!(is_trusted_installer_url(
        "https://github.com/DimonQuest/ScribaDemon/releases/download/v0.2.0/ScribaDemon_0.2.0_x64-setup.exe"
    ));
    assert!(!is_trusted_installer_url(
        "http://github.com/DimonQuest/ScribaDemon/releases/download/v0.2.0/ScribaDemon_0.2.0_x64-setup.exe"
    ));
    assert!(!is_trusted_installer_url(
        "https://example.test/ScribaDemon_0.2.0_x64-setup.exe"
    ));
    assert!(!is_trusted_installer_url(
        "https://github.com/DimonQuest/ScribaDemon/releases/tag/v0.2.0"
    ));
    assert!(!is_trusted_installer_url(
        "https://github.com.evil.test/o/r/releases/download/v1/setup.exe"
    ));
}

#[test]
fn disabled_checks_short_circuit_before_any_network_work() {
    assert_eq!(check("0.1.0", false), Status::Disabled);
}

#[test]
fn offline_and_http_failures_become_non_fatal_statuses() {
    assert_eq!(
        status_from_error(NetError::Offline("dns".into())),
        Status::Offline
    );
    assert_eq!(
        status_from_error(NetError::Http(404)),
        Status::Error {
            code: ErrorCode::NotFound,
            status: None,
        }
    );
    assert_eq!(
        status_from_error(NetError::Http(401)),
        Status::Error {
            code: ErrorCode::Unauthorized,
            status: None,
        }
    );
    assert_eq!(
        status_from_error(NetError::Http(500)),
        Status::Error {
            code: ErrorCode::Http,
            status: Some(500),
        }
    );
    // Every failure is a fixed code; the frontend owns all user-facing text.
    for error in [
        NetError::Http(403),
        NetError::Http(404),
        NetError::Protocol(ErrorCode::ResponseTooLarge),
    ] {
        let code = match status_from_error(error) {
            Status::Error { code, .. } => serde_json::to_string(&code).unwrap(),
            other => panic!("expected an error code, got {other:?}"),
        };
        assert!(code.starts_with('"') && code.ends_with('"'));
    }
}

#[test]
fn installation_requires_explicit_confirmation_and_a_github_exe() {
    let setup = "https://github.com/o/r/releases/download/v1/ScribaDemon_1.0.0_x64-setup.exe";
    assert_eq!(
        prepare_install(true, setup).unwrap(),
        "ScribaDemon_1.0.0_x64-setup.exe"
    );
    assert_eq!(
        prepare_install(false, setup),
        Err(ErrorCode::ConfirmationRequired)
    );
    assert_eq!(
        prepare_install(true, "https://example.test/ScribaDemon_1.0.0_x64-setup.exe"),
        Err(ErrorCode::UntrustedInstaller)
    );
    assert_eq!(
        prepare_install(
            true,
            "https://github.com/o/r/releases/download/v1/ScribaDemon-portable-x64.zip"
        ),
        Err(ErrorCode::NotInstaller)
    );
    assert_eq!(
        prepare_install(true, "http://github.com/o/r/releases/download/v1/setup.exe"),
        Err(ErrorCode::UntrustedInstaller)
    );
}

#[test]
fn installer_file_names_are_sanitized_and_queries_are_ignored() {
    assert_eq!(
        installer_file_name(
            "https://github.com/o/r/releases/download/v1/ScribaDemon_0.2.0_x64-setup.exe"
        ),
        "ScribaDemon_0.2.0_x64-setup.exe"
    );
    assert_eq!(
        installer_file_name(
            "https://github.com/o/r/releases/download/v1/ScribaDemon_0.2.0_x64-setup.exe?token=abc"
        ),
        "ScribaDemon_0.2.0_x64-setup.exe"
    );
    assert_eq!(
        installer_file_name("https://github.com/o/r/releases/download/v1/evil%2F..%5Cname.exe"),
        "evil2F..5Cname.exe"
    );
    assert_eq!(
        installer_file_name("https://github.com/"),
        "ScribaDemon-update.exe"
    );
    assert_eq!(
        installer_file_name("https://github.com/.."),
        "ScribaDemon-update.exe"
    );
}

// --- Persisted toggle ------------------------------------------------------

#[test]
fn update_checks_default_on_and_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    let prefs = Preferences::open(&path).unwrap();
    assert!(prefs.update_checks_enabled().unwrap());
    prefs.set_update_checks_enabled(false).unwrap();
    drop(prefs);
    assert!(!Preferences::open(&path)
        .unwrap()
        .update_checks_enabled()
        .unwrap());
}

#[test]
fn an_existing_settings_database_gains_the_toggle_without_losing_other_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite");
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE launch (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                start_hidden INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO launch(id, start_hidden) VALUES(1, 1);",
        )
        .unwrap();
    }
    let prefs = Preferences::open(&path).unwrap();
    assert!(prefs.start_hidden().unwrap());
    assert!(prefs.update_checks_enabled().unwrap());
    prefs.set_update_checks_enabled(false).unwrap();
    drop(prefs);
    let reopened = Preferences::open(&path).unwrap();
    assert!(reopened.start_hidden().unwrap());
    assert!(!reopened.update_checks_enabled().unwrap());
}
