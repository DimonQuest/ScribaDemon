use rusqlite::{Connection, Result};
use std::path::Path;

pub struct Preferences(Connection);

impl Preferences {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS launch (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                start_hidden INTEGER NOT NULL DEFAULT 0
            );
            INSERT OR IGNORE INTO launch(id) VALUES(1);",
        )?;
        Ok(Self(db))
    }

    pub fn start_hidden(&self) -> Result<bool> {
        self.0.query_row("SELECT start_hidden FROM launch WHERE id = 1", [], |row| row.get(0))
    }

    pub fn set_start_hidden(&self, enabled: bool) -> Result<()> {
        self.0.execute("UPDATE launch SET start_hidden = ? WHERE id = 1", [enabled])?;
        Ok(())
    }
}

// Shared speech boundary for local capture and diagnostics.
pub use scriba_speech::{SpeechEngine, SpeechError, Vosk};
pub mod audio;
pub mod drafts;
pub mod models;
pub mod gesture;
pub mod insertion;
