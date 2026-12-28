use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since the Unix epoch, shared by the persisted stores and commands.
pub fn unix_now() -> std::result::Result<i64, &'static str> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock")?
        .as_secs();
    seconds.try_into().map_err(|_| "clock")
}

/// First-run wizard state persisted across launches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Onboarding {
    pub done: bool,
    pub profile: String,
    pub language: String,
}

impl Default for Onboarding {
    fn default() -> Self {
        Self { done: false, profile: String::new(), language: String::new() }
    }
}

pub struct Preferences(Connection);

impl Preferences {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS launch (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                start_hidden INTEGER NOT NULL DEFAULT 0
            );
            INSERT OR IGNORE INTO launch(id) VALUES(1);
            CREATE TABLE IF NOT EXISTS translation (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                enabled INTEGER NOT NULL DEFAULT 1,
                python TEXT NOT NULL DEFAULT '',
                worker TEXT NOT NULL DEFAULT '',
                models TEXT NOT NULL DEFAULT ''
            );
            INSERT OR IGNORE INTO translation(id) VALUES(1);
            CREATE TABLE IF NOT EXISTS onboarding (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                done INTEGER NOT NULL DEFAULT 0,
                profile TEXT NOT NULL DEFAULT '',
                language TEXT NOT NULL DEFAULT ''
            );
            INSERT OR IGNORE INTO onboarding(id) VALUES(1);
            CREATE TABLE IF NOT EXISTS updates (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                enabled INTEGER NOT NULL DEFAULT 1
            );
            INSERT OR IGNORE INTO updates(id) VALUES(1);
            CREATE TABLE IF NOT EXISTS external_api (
                op TEXT PRIMARY KEY CHECK(op IN ('speech','translation','enhance')),
                external INTEGER NOT NULL DEFAULT 0,
                base_url TEXT NOT NULL DEFAULT '',
                model TEXT NOT NULL DEFAULT '',
                key_blob BLOB NOT NULL DEFAULT x''
            );",
        )?;
        for op in external::OPERATIONS {
            db.execute(
                "INSERT OR IGNORE INTO external_api(op) VALUES(?1)",
                [op],
            )?;
        }
        Ok(Self(db))
    }

    pub fn onboarding(&self) -> Result<Onboarding> {
        self.0.query_row(
            "SELECT done, profile, language FROM onboarding WHERE id = 1",
            [],
            |row| {
                Ok(Onboarding {
                    done: row.get::<_, i64>(0)? != 0,
                    profile: row.get(1)?,
                    language: row.get(2)?,
                })
            },
        )
    }

    pub fn set_onboarding(&self, state: &Onboarding) -> Result<()> {
        self.0.execute(
            "UPDATE onboarding SET done = ?1, profile = ?2, language = ?3 WHERE id = 1",
            params![state.done, state.profile, state.language],
        )?;
        Ok(())
    }

    /// Decrypted provider settings. The key lives here only in memory, right
    /// before it signs a request; the database stores a DPAPI blob.
    pub fn external_settings(&self) -> Result<external::Settings> {
        let mut settings = external::Settings::default();
        let mut statement = self.0.prepare(
            "SELECT op, external, base_url, model, key_blob FROM external_api",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)? != 0,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Vec<u8>>(4)?,
            ))
        })?;
        for row in rows {
            let (op, external, base_url, model, key_blob) = row?;
            // A corrupt or foreign DPAPI blob must fail the load instead
            // of silently acting as an empty key (which would overwrite
            // the stored secret on the next save).
            let key = decode_external_key(&key_blob)?;
            let endpoint = external::Endpoint {
                external,
                base_url,
                model,
                key,
            };
            match op.as_str() {
                "speech" => settings.speech = endpoint,
                "translation" => settings.translation = endpoint,
                "enhance" => settings.enhance = endpoint,
                _ => {}
            }
        }
        Ok(settings)
    }

    /// Cheap flag check for local processing paths: it must not decrypt (or
    /// fail on) an unrelated provider's key.
    pub fn external_enabled(&self, operation: &str) -> Result<bool> {
        self.0
            .query_row(
                "SELECT external FROM external_api WHERE op = ?1",
                [operation],
                |row| row.get::<_, i64>(0),
            )
            .map(|value| value != 0)
    }

    /// One provider endpoint, decrypted only when it is actually used.
    pub fn external_endpoint(&self, operation: &str) -> Result<external::Endpoint> {
        let (external, base_url, model, key_blob) = self.0.query_row(
            "SELECT external, base_url, model, key_blob FROM external_api WHERE op = ?1",
            [operation],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? != 0,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                ))
            },
        )?;
        Ok(external::Endpoint {
            external,
            base_url,
            model,
            key: decode_external_key(&key_blob)?,
        })
    }

    pub fn set_external_settings(&self, settings: &external::Settings) -> Result<()> {
        for (op, endpoint) in [
            ("speech", &settings.speech),
            ("translation", &settings.translation),
            ("enhance", &settings.enhance),
        ] {
            let blob = if endpoint.key.is_empty() {
                Vec::new()
            } else {
                drafts::dpapi(endpoint.key.as_bytes(), true).map_err(|_| {
                    rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(
                        "protection",
                    )))
                })?
            };
            self.0.execute(
                "UPDATE external_api SET external = ?2, base_url = ?3, model = ?4, key_blob = ?5 \
                 WHERE op = ?1",
                params![op, endpoint.external, endpoint.base_url, endpoint.model, blob],
            )?;
        }
        Ok(())
    }

    pub fn start_hidden(&self) -> Result<bool> {
        self.0.query_row("SELECT start_hidden FROM launch WHERE id = 1", [], |row| row.get(0))
    }

    pub fn set_start_hidden(&self, enabled: bool) -> Result<()> {
        self.0.execute("UPDATE launch SET start_hidden = ? WHERE id = 1", [enabled])?;
        Ok(())
    }

    /// Whether the app may contact GitHub Releases. Enabled by default and
    /// persisted in the same SQLite file as the other preferences.
    pub fn update_checks_enabled(&self) -> Result<bool> {
        self.0.query_row("SELECT enabled FROM updates WHERE id = 1", [], |row| row.get(0))
    }

    pub fn set_update_checks_enabled(&self, enabled: bool) -> Result<()> {
        self.0.execute("UPDATE updates SET enabled = ? WHERE id = 1", [enabled])?;
        Ok(())
    }

    pub fn translation_settings(&self) -> Result<translation::Settings> {
        self.0.query_row(
            "SELECT enabled, python, worker, models FROM translation WHERE id = 1",
            [],
            |row| {
                Ok(translation::Settings {
                    enabled: row.get::<_, i64>(0)? != 0,
                    python: row.get(1)?,
                    worker: row.get(2)?,
                    models: row.get(3)?,
                })
            },
        )
    }

    pub fn set_translation_settings(&self, settings: &translation::Settings) -> Result<()> {
        self.0.execute(
            "UPDATE translation SET enabled = ?1, python = ?2, worker = ?3, models = ?4 WHERE id = 1",
            params![
                settings.enabled,
                settings.python,
                settings.worker,
                settings.models
            ],
        )?;
        Ok(())
    }
}

fn decode_external_key(blob: &[u8]) -> Result<String> {
    if blob.is_empty() {
        return Ok(String::new());
    }
    let bytes = drafts::dpapi(blob, false).map_err(|_| {
        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other("protection")))
    })?;
    String::from_utf8(bytes).map_err(|_| {
        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other("protection")))
    })
}

// Shared speech boundary for local capture and diagnostics.
pub use scriba_speech::{SpeechEngine, SpeechError, Vosk};
pub mod audio;
pub mod drafts;
pub mod external;
pub mod history;
pub mod models;
pub mod place;
pub mod gesture;
pub mod insertion;
pub mod translation;
pub mod updates;
