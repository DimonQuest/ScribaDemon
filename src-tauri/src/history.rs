use crate::drafts::dpapi;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;

type Result<T> = std::result::Result<T, &'static str>;

/// Newest results kept on disk; older rows are trimmed on every insert.
pub const HISTORY_LIMIT: i64 = 50;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: i64,
    pub text: String,
    pub created: i64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Privacy {
    pub history_enabled: bool,
    pub incognito: bool,
    /// Reserved: nothing is ever sent anywhere; the flag only persists the choice.
    pub telemetry: bool,
}

pub struct HistoryStore(Connection);

impl HistoryStore {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path).map_err(|_| "store")?)
    }

    fn init(db: Connection) -> Result<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT, body BLOB NOT NULL,
                created INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS privacy (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                history_enabled INTEGER NOT NULL DEFAULT 1,
                incognito INTEGER NOT NULL DEFAULT 0,
                telemetry INTEGER NOT NULL DEFAULT 0
            );
            INSERT OR IGNORE INTO privacy(id) VALUES (1);",
        )
        .map_err(|_| "store")?;
        Ok(Self(db))
    }

    pub fn privacy(&self) -> Result<Privacy> {
        self.0
            .query_row(
                "SELECT history_enabled, incognito, telemetry FROM privacy WHERE id = 1",
                [],
                |row| {
                    Ok(Privacy {
                        history_enabled: row.get::<_, i64>(0)? != 0,
                        incognito: row.get::<_, i64>(1)? != 0,
                        telemetry: row.get::<_, i64>(2)? != 0,
                    })
                },
            )
            .map_err(|_| "store")
    }

    fn set_flag(&self, column: &str, enabled: bool) -> Result<()> {
        if !matches!(column, "history_enabled" | "incognito" | "telemetry") {
            return Err("setting");
        }
        self.0
            .execute(
                &format!("UPDATE privacy SET {column} = ? WHERE id = 1"),
                [enabled as i64],
            )
            .map(|_| ())
            .map_err(|_| "setting")
    }

    pub fn set_history_enabled(&self, enabled: bool) -> Result<()> {
        self.set_flag("history_enabled", enabled)
    }

    pub fn set_incognito(&self, enabled: bool) -> Result<()> {
        self.set_flag("incognito", enabled)
    }

    pub fn set_telemetry(&self, enabled: bool) -> Result<()> {
        self.set_flag("telemetry", enabled)
    }

    /// Stores an encrypted result. Returns `None` without touching the disk
    /// when history is disabled, incognito is on, or the text is blank.
    pub fn add(&self, text: &str, now: i64) -> Result<Option<i64>> {
        if text.trim().is_empty() {
            return Ok(None);
        }
        let privacy = self.privacy()?;
        if !privacy.history_enabled || privacy.incognito {
            return Ok(None);
        }
        if text.len() > 2_000_000 {
            return Err("size");
        }
        let body = dpapi(text.as_bytes(), true)?;
        self.0
            .execute(
                "INSERT INTO history (body, created) VALUES (?, ?)",
                params![body, now],
            )
            .map_err(|_| "store")?;
        self.0
            .execute(
                "DELETE FROM history WHERE id NOT IN (
                    SELECT id FROM history ORDER BY created DESC, id DESC LIMIT ?1
                )",
                [HISTORY_LIMIT],
            )
            .map_err(|_| "store")?;
        Ok(Some(self.0.last_insert_rowid()))
    }

    /// Newest first. Empty while history is disabled or incognito is on;
    /// stored rows are kept untouched in both cases.
    pub fn list(&self) -> Result<Vec<Entry>> {
        let privacy = self.privacy()?;
        if !privacy.history_enabled || privacy.incognito {
            return Ok(Vec::new());
        }
        let mut query = self
            .0
            .prepare(
                "SELECT id, body, created FROM history
                 ORDER BY created DESC, id DESC LIMIT ?1",
            )
            .map_err(|_| "store")?;
        let rows = query
            .query_map([HISTORY_LIMIT], |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get(2)?,
                ))
            })
            .map_err(|_| "store")?;
        rows.map(|row| {
            let (id, body, created) = row.map_err(|_| "store")?;
            let text = String::from_utf8(dpapi(&body, false)?).map_err(|_| "protection")?;
            Ok(Entry { id, text, created })
        })
        .collect()
    }

    pub fn clear(&self) -> Result<()> {
        self.0
            .execute("DELETE FROM history", [])
            .map(|_| ())
            .map_err(|_| "store")
    }
}
