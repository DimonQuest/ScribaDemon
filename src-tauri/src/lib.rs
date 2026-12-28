use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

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
            INSERT OR IGNORE INTO updates(id) VALUES(1);",
        )?;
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

// Shared speech boundary for local capture and diagnostics.
pub use scriba_speech::{SpeechEngine, SpeechError, Vosk};
pub mod audio;
pub mod drafts;
pub mod history;
pub mod models;
pub mod place;
pub mod gesture;
pub mod insertion;
pub mod translation;
pub mod updates;
