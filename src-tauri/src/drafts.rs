use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{collections::HashMap, path::Path, ptr, slice};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};

type Result<T> = std::result::Result<T, &'static str>;

pub(crate) fn dpapi(input: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into().map_err(|_| "size")?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // Both calls borrow DATA_BLOB input and return an owned LocalAlloc buffer.
    unsafe {
        let success = if encrypt {
            CryptProtectData(
                &data,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &data,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
                &mut output,
            )
        };
        if success == 0 || output.pbData.is_null() {
            return Err("protection");
        }
        let result = slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

#[derive(Serialize, Clone)]
pub struct Draft {
    pub id: i64,
    pub title: String,
    pub text: String,
    /// Input place key this draft belongs to, `None` for manual drafts.
    pub place: Option<String>,
    /// Revision bumped by every save. Old bindings cannot overwrite newer edits.
    pub version: i64,
}

/// Ties a dictation session to one place draft. A late result may only finish
/// into the exact draft revision that was bound, so it can never overwrite a
/// manual edit, another place or a deleted draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    place: String,
    label: String,
    draft: i64,
    version: i64,
    /// Place deletion counter when the binding was made. A draft deleted after
    /// that point can never be created again by a late result.
    deleted: i64,
    memory: bool,
}

impl Binding {
    pub fn place(&self) -> &str {
        &self.place
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Bindings made while incognito is on belong to the in-memory store.
    pub fn in_memory(&self) -> bool {
        self.memory
    }
}

pub struct DraftStore(Connection);

impl DraftStore {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path).map_err(|_| "store")?)
    }

    fn init(db: Connection) -> Result<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS draft (
                id INTEGER PRIMARY KEY AUTOINCREMENT, title BLOB NOT NULL,
                body BLOB NOT NULL, modified INTEGER NOT NULL,
                place TEXT, version INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS draft_settings (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                days INTEGER NOT NULL CHECK(days BETWEEN 1 AND 365)
            );
            CREATE TABLE IF NOT EXISTS place_deleted (
                place TEXT PRIMARY KEY, stamp INTEGER NOT NULL
            );
            INSERT OR IGNORE INTO draft_settings VALUES (1, 7);",
        )
        .map_err(|_| "store")?;
        // Databases created before independent drafts gain the binding columns.
        let columns: Vec<String> = {
            let mut query = db
                .prepare("PRAGMA table_info(draft)")
                .map_err(|_| "store")?;
            let rows = query
                .query_map([], |row| row.get::<_, String>(1))
                .map_err(|_| "store")?;
            rows.collect::<std::result::Result<_, _>>().map_err(|_| "store")?
        };
        if !columns.iter().any(|column| column == "place") {
            db.execute("ALTER TABLE draft ADD COLUMN place TEXT", [])
                .map_err(|_| "store")?;
        }
        if !columns.iter().any(|column| column == "version") {
            db.execute(
                "ALTER TABLE draft ADD COLUMN version INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(|_| "store")?;
        }
        Ok(Self(db))
    }

    pub fn retention(&self) -> Result<u16> {
        self.0
            .query_row("SELECT days FROM draft_settings WHERE id = 1", [], |row| {
                row.get(0)
            })
            .map_err(|_| "store")
    }

    pub fn set_retention(&self, days: u16) -> Result<()> {
        self.0
            .execute("UPDATE draft_settings SET days = ? WHERE id = 1", [days])
            .map(|_| ())
            .map_err(|_| "retention")
    }

    fn expire(&self, now: i64) -> Result<()> {
        let cutoff = now.saturating_sub(i64::from(self.retention()?) * 86_400);
        let places: Vec<String> = {
            let mut query = self
                .0
                .prepare("SELECT DISTINCT place FROM draft WHERE modified <= ? AND place IS NOT NULL")
                .map_err(|_| "store")?;
            let rows = query
                .query_map([cutoff], |row| row.get::<_, String>(0))
                .map_err(|_| "store")?;
            rows.collect::<std::result::Result<_, _>>().map_err(|_| "store")?
        };
        for place in places {
            self.bury(&place)?;
        }
        self.0
            .execute("DELETE FROM draft WHERE modified <= ?", [cutoff])
            .map(|_| ())
            .map_err(|_| "store")
    }

    fn tombstone(&self, place: &str) -> Result<i64> {
        self.0
            .query_row(
                "SELECT stamp FROM place_deleted WHERE place = ?1",
                [place],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| "store")
            .map(|stamp| stamp.unwrap_or(0))
    }

    fn bury(&self, place: &str) -> Result<()> {
        self.0
            .execute(
                "INSERT INTO place_deleted (place, stamp) VALUES (?1, 1)
                 ON CONFLICT(place) DO UPDATE SET stamp = stamp + 1",
                [place],
            )
            .map(|_| ())
            .map_err(|_| "store")
    }

    pub fn save(
        &self,
        id: Option<i64>,
        title: &str,
        text: &str,
        expected_version: i64,
        now: i64,
    ) -> Result<i64> {
        self.expire(now)?;
        if title.len() > 1024 || text.len() > 2_000_000 {
            return Err("size");
        }
        let title = dpapi(title.as_bytes(), true)?;
        let text = dpapi(text.as_bytes(), true)?;
        if let Some(id) = id {
            let modified = self
                .0
                .execute(
                    "UPDATE draft SET title = ?1, body = ?2, modified = ?3,
                     version = version + 1 WHERE id = ?4 AND version = ?5",
                    params![title, text, now, id, expected_version],
                )
                .map_err(|_| "store")?;
            if modified == 1 {
                return Ok(id);
            }
            let exists: bool = self
                .0
                .query_row("SELECT 1 FROM draft WHERE id = ?1", [id], |_| Ok(()))
                .optional()
                .map_err(|_| "store")?
                .is_some();
            return Err(if exists { "conflict" } else { "expired" });
        }
        if expected_version != 0 {
            return Err("version");
        }
        self.0
            .execute(
                "INSERT INTO draft (title, body, modified) VALUES (?, ?, ?)",
                params![title, text, now],
            )
            .map_err(|_| "store")?;
        Ok(self.0.last_insert_rowid())
    }

    fn place_row(&self, place: &str) -> Result<Option<(i64, i64, Vec<u8>, Vec<u8>)>> {
        let mut query = self
            .0
            .prepare(
                "SELECT id, version, title, body FROM draft WHERE place = ?1
                 ORDER BY modified DESC, id DESC LIMIT 1",
            )
            .map_err(|_| "store")?;
        let mut rows = query
            .query_map([place], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(|_| "store")?;
        rows.next()
            .transpose()
            .map_err(|_| "store")
    }

    /// Saves the editable draft of an input place only when it still has the
    /// revision the caller read. Every successful save bumps the revision, so
    /// a late fragment that appended meanwhile makes this save fail with
    /// `conflict` instead of overwriting it. A missing draft is `deleted`
    /// unless this is the first draft of a place that was never deleted.
    pub fn save_place(
        &self,
        place: &str,
        title: &str,
        text: &str,
        expected_version: i64,
        now: i64,
    ) -> Result<i64> {
        self.expire(now)?;
        if place.trim().is_empty() || place.len() > 512 || title.len() > 1024 || text.len() > 2_000_000 {
            return Err("size");
        }
        if expected_version < 0 {
            return Err("version");
        }
        let title = dpapi(title.as_bytes(), true)?;
        let body = dpapi(text.as_bytes(), true)?;
        match self.place_row(place)? {
            Some((id, version, _, _)) => {
                if version != expected_version {
                    return Err("conflict");
                }
                let updated = self
                    .0
                    .execute(
                        "UPDATE draft SET title = ?1, body = ?2, modified = ?3,
                         version = version + 1 WHERE id = ?4 AND version = ?5",
                        params![title, body, now, id, version],
                    )
                    .map_err(|_| "store")?;
                if updated == 1 {
                    Ok(id)
                } else {
                    Err("conflict")
                }
            }
            None => {
                if expected_version != 0 || self.tombstone(place)? != 0 {
                    return Err("deleted");
                }
                self.0
                    .execute(
                        "INSERT INTO draft (title, body, modified, place) VALUES (?, ?, ?, ?)",
                        params![title, body, now, place],
                    )
                    .map_err(|_| "store")?;
                Ok(self.0.last_insert_rowid())
            }
        }
    }

    /// Restores the current draft of an input place, if any.
    pub fn place_draft(&self, place: &str, now: i64) -> Result<Option<Draft>> {
        self.expire(now)?;
        let Some((id, version, title, body)) = self.place_row(place)? else {
            return Ok(None);
        };
        let decode = |encrypted: &[u8]| {
            String::from_utf8(dpapi(encrypted, false)?).map_err(|_| "protection")
        };
        Ok(Some(Draft {
            id,
            title: decode(&title)?,
            text: decode(&body)?,
            place: Some(place.to_string()),
            version,
        }))
    }

    pub fn delete_place(&self, place: &str) -> Result<()> {
        self.bury(place)?;
        self.0
            .execute("DELETE FROM draft WHERE place = ?1", [place])
            .map(|_| ())
            .map_err(|_| "store")
    }

    /// Binds a dictation session to the draft of `place` as it exists now.
    pub fn bind(&self, place: &str, now: i64) -> Result<Binding> {
        self.bind_labeled(place, "", now)
    }

    /// Like `bind`, but remembers a display label for a draft created later.
    pub fn bind_labeled(&self, place: &str, label: &str, now: i64) -> Result<Binding> {
        self.expire(now)?;
        let (draft, version) = match self.place_row(place)? {
            Some((id, version, _, _)) => (id, version),
            None => (0, 0),
        };
        Ok(Binding {
            place: place.to_string(),
            label: label.to_string(),
            draft,
            version,
            deleted: self.tombstone(place)?,
            memory: false,
        })
    }

    /// Finishes a recorded fragment into the bound place draft. Fails with
    /// `deleted` when the draft is gone and `stale` when it was edited or
    /// replaced after binding; a failing late result never touches any draft.
    pub fn finish(&self, binding: &Binding, fragment: &str, now: i64) -> Result<i64> {
        self.expire(now)?;
        if binding.in_memory() {
            return Err("store");
        }
        if fragment.trim().is_empty() || fragment.len() > 2_000_000 {
            return Err("size");
        }
        match self.place_row(&binding.place)? {
            None if binding.draft == 0 => {
                if self.tombstone(&binding.place)? != binding.deleted {
                    return Err("deleted");
                }
                let title = dpapi(binding.label.as_bytes(), true)?;
                let body = dpapi(fragment.trim().as_bytes(), true)?;
                self.0
                    .execute(
                        "INSERT INTO draft (title, body, modified, place) VALUES (?, ?, ?, ?)",
                        params![title, body, now, binding.place],
                    )
                    .map_err(|_| "store")?;
                Ok(self.0.last_insert_rowid())
            }
            None => Err("deleted"),
            Some((id, version, _, body)) => {
                if id != binding.draft || version != binding.version {
                    return Err("stale");
                }
                let existing = String::from_utf8(dpapi(&body, false)?).map_err(|_| "protection")?;
                let merged = join(&existing, fragment);
                if merged == existing {
                    return Ok(id);
                }
                let updated = self
                    .0
                    .execute(
                        "UPDATE draft SET body = ?1, modified = ?2, version = version + 1
                         WHERE id = ?3 AND version = ?4",
                        params![dpapi(merged.as_bytes(), true)?, now, id, version],
                    )
                    .map_err(|_| "store")?;
                (updated == 1).then_some(id).ok_or("stale")
            }
        }
    }

    pub fn list(&self, now: i64) -> Result<Vec<Draft>> {
        self.expire(now)?;
        let mut query = self
            .0
            .prepare(
                "SELECT id, title, body, place, version FROM draft
                 ORDER BY modified DESC, id DESC",
            )
            .map_err(|_| "store")?;
        let rows = query
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(|_| "store")?;
        rows.map(|row| {
            let (id, title, text, place, version) = row.map_err(|_| "store")?;
            let decode = |encrypted: &[u8]| {
                String::from_utf8(dpapi(encrypted, false)?).map_err(|_| "protection")
            };
            Ok(Draft {
                id,
                title: decode(&title)?,
                text: decode(&text)?,
                place,
                version,
            })
        })
        .collect()
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let place: Option<Option<String>> = self
            .0
            .query_row("SELECT place FROM draft WHERE id = ?1", [id], |row| row.get(0))
            .optional()
            .map_err(|_| "store")?;
        if let Some(Some(place)) = place {
            self.bury(&place)?;
        }
        self.0
            .execute("DELETE FROM draft WHERE id = ?", [id])
            .map(|_| ())
            .map_err(|_| "store")
    }
}

/// Joins a late fragment to the existing draft with a space so the merged text
/// stays insertable as a single line.
fn join(existing: &str, fragment: &str) -> String {
    match (existing.trim_end(), fragment.trim()) {
        ("", fragment) => fragment.to_string(),
        (existing, "") => existing.to_string(),
        (existing, fragment) => format!("{existing} {fragment}"),
    }
}

/// Drafts saved while incognito is on. They live in process memory only and
/// disappear with the process, so a crash can never expose them on disk.
/// Ids are negative and never collide with the encrypted store.
pub struct MemoryDrafts {
    rows: Vec<Draft>,
    deleted: HashMap<String, i64>,
    next: i64,
}

impl MemoryDrafts {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            deleted: HashMap::new(),
            next: -1,
        }
    }

    fn row_index(&self, place: &str) -> Option<usize> {
        self.rows
            .iter()
            .rposition(|row| row.place.as_deref() == Some(place))
    }

    fn bury(&mut self, place: &str) {
        *self.deleted.entry(place.to_owned()).or_insert(0) += 1;
    }

    fn stamp(&self, place: &str) -> i64 {
        self.deleted.get(place).copied().unwrap_or(0)
    }

    pub fn save(
        &mut self,
        id: Option<i64>,
        title: &str,
        text: &str,
        expected_version: i64,
    ) -> Result<i64> {
        if title.len() > 1024 || text.len() > 2_000_000 {
            return Err("size");
        }
        if let Some(id) = id {
            return match self.rows.iter_mut().find(|row| row.id == id) {
                Some(row) if row.version == expected_version => {
                    row.title = title.to_owned();
                    row.text = text.to_owned();
                    row.version += 1;
                    Ok(id)
                }
                Some(_) => Err("conflict"),
                None => Err("expired"),
            };
        }
        if expected_version != 0 {
            return Err("version");
        }
        let id = self.next;
        self.next -= 1;
        self.rows.push(Draft {
            id,
            title: title.to_owned(),
            text: text.to_owned(),
            place: None,
            version: 0,
        });
        Ok(id)
    }

    pub fn save_place(
        &mut self,
        place: &str,
        title: &str,
        text: &str,
        expected_version: i64,
    ) -> Result<i64> {
        if place.trim().is_empty()
            || place.len() > 512
            || title.len() > 1024
            || text.len() > 2_000_000
        {
            return Err("size");
        }
        if expected_version < 0 {
            return Err("version");
        }
        match self.row_index(place) {
            Some(index) => {
                let row = &mut self.rows[index];
                if row.version != expected_version {
                    return Err("conflict");
                }
                row.title = title.to_owned();
                row.text = text.to_owned();
                row.version += 1;
                Ok(row.id)
            }
            None => {
                if expected_version != 0 || self.stamp(place) != 0 {
                    return Err("deleted");
                }
                let id = self.next;
                self.next -= 1;
                self.rows.push(Draft {
                    id,
                    title: title.to_owned(),
                    text: text.to_owned(),
                    place: Some(place.to_owned()),
                    version: 0,
                });
                Ok(id)
            }
        }
    }

    pub fn place_draft(&self, place: &str) -> Option<Draft> {
        self.row_index(place).map(|index| self.rows[index].clone())
    }

    pub fn delete_place(&mut self, place: &str) -> Result<()> {
        self.bury(place);
        self.rows.retain(|row| row.place.as_deref() != Some(place));
        Ok(())
    }

    pub fn bind(&self, place: &str) -> Binding {
        self.bind_labeled(place, "")
    }

    pub fn bind_labeled(&self, place: &str, label: &str) -> Binding {
        let (draft, version) = self
            .row_index(place)
            .map(|index| (self.rows[index].id, self.rows[index].version))
            .unwrap_or((0, 0));
        Binding {
            place: place.to_owned(),
            label: label.to_owned(),
            draft,
            version,
            deleted: self.stamp(place),
            memory: true,
        }
    }

    pub fn finish(&mut self, binding: &Binding, fragment: &str) -> Result<i64> {
        if !binding.in_memory() {
            return Err("store");
        }
        if fragment.trim().is_empty() || fragment.len() > 2_000_000 {
            return Err("size");
        }
        match self.row_index(&binding.place) {
            None if binding.draft == 0 => {
                if self.stamp(&binding.place) != binding.deleted {
                    return Err("deleted");
                }
                let id = self.next;
                self.next -= 1;
                self.rows.push(Draft {
                    id,
                    title: binding.label.clone(),
                    text: fragment.trim().to_owned(),
                    place: Some(binding.place.clone()),
                    version: 0,
                });
                Ok(id)
            }
            None => Err("deleted"),
            Some(index) => {
                let row = &mut self.rows[index];
                if row.id != binding.draft || row.version != binding.version {
                    return Err("stale");
                }
                let merged = join(&row.text, fragment);
                if merged == row.text {
                    return Ok(row.id);
                }
                row.text = merged;
                row.version += 1;
                Ok(row.id)
            }
        }
    }

    pub fn delete(&mut self, id: i64) -> Result<()> {
        let Some(index) = self.rows.iter().position(|row| row.id == id) else {
            return Err("missing");
        };
        if let Some(place) = self.rows[index].place.clone() {
            self.bury(&place);
        }
        self.rows.remove(index);
        Ok(())
    }

    pub fn list(&self) -> Vec<Draft> {
        self.rows.iter().rev().cloned().collect()
    }
}
