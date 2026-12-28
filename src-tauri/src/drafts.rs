use rusqlite::{params, Connection};
use serde::Serialize;
use std::{path::Path, ptr, slice};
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
                body BLOB NOT NULL, modified INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS draft_settings (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                days INTEGER NOT NULL CHECK(days BETWEEN 1 AND 365)
            );
            INSERT OR IGNORE INTO draft_settings VALUES (1, 7);",
        )
        .map_err(|_| "store")?;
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
        self.0
            .execute("DELETE FROM draft WHERE modified <= ?", [cutoff])
            .map(|_| ())
            .map_err(|_| "store")
    }

    pub fn save(&self, id: Option<i64>, title: &str, text: &str, now: i64) -> Result<i64> {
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
                    "UPDATE draft SET title = ?1, body = ?2, modified = ?3 WHERE id = ?4",
                    params![title, text, now, id],
                )
                .map_err(|_| "store")?;
            return if modified == 1 {
                Ok(id)
            } else {
                Err("expired")
            };
        }
        self.0
            .execute(
                "INSERT INTO draft (title, body, modified) VALUES (?, ?, ?)",
                params![title, text, now],
            )
            .map_err(|_| "store")?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn list(&self, now: i64) -> Result<Vec<Draft>> {
        self.expire(now)?;
        let mut query = self
            .0
            .prepare("SELECT id, title, body FROM draft ORDER BY modified DESC, id DESC")
            .map_err(|_| "store")?;
        let rows = query
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(|_| "store")?;
        rows.map(|row| {
            let (id, title, text) = row.map_err(|_| "store")?;
            let decode = |encrypted: &[u8]| {
                String::from_utf8(dpapi(encrypted, false)?).map_err(|_| "protection")
            };
            Ok(Draft {
                id,
                title: decode(&title)?,
                text: decode(&text)?,
            })
        })
        .collect()
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.0
            .execute("DELETE FROM draft WHERE id = ?", [id])
            .map(|_| ())
            .map_err(|_| "store")
    }
}

/// Drafts saved while incognito is on. They live in process memory only and
/// disappear with the process, so a crash can never expose them on disk.
/// Ids are negative and never collide with the encrypted store.
pub struct MemoryDrafts {
    rows: Vec<Draft>,
    next: i64,
}

impl MemoryDrafts {
    pub fn new() -> Self {
        Self { rows: Vec::new(), next: -1 }
    }

    pub fn save(&mut self, id: Option<i64>, title: &str, text: &str) -> Result<i64> {
        if title.len() > 1024 || text.len() > 2_000_000 {
            return Err("size");
        }
        if let Some(id) = id {
            return match self.rows.iter_mut().find(|row| row.id == id) {
                Some(row) => {
                    row.title = title.to_owned();
                    row.text = text.to_owned();
                    Ok(id)
                }
                None => Err("expired"),
            };
        }
        let id = self.next;
        self.next -= 1;
        self.rows.push(Draft { id, title: title.to_owned(), text: text.to_owned() });
        Ok(id)
    }

    pub fn delete(&mut self, id: i64) -> Result<()> {
        let before = self.rows.len();
        self.rows.retain(|row| row.id != id);
        if self.rows.len() == before { Err("missing") } else { Ok(()) }
    }

    pub fn list(&self) -> Vec<Draft> {
        self.rows.clone()
    }
}
