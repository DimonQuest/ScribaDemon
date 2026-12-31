use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Serialize)]
pub struct Installed {
    pub id: i64,
    pub path: String,
    pub managed: bool,
    pub name: String,
}

pub struct Store {
    root: PathBuf,
    /// Optional folder next to the executable with models shipped by the
    /// installer/portable archive (`models/`). They are listed as installed
    /// but not managed by the download manager.
    bundled: Option<PathBuf>,
}
fn validate(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || !matches!(path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        || ["am/final.mdl", "conf/model.conf"]
            .iter()
            .any(|f| !path.join(f).is_file())
    {
        return Err("model");
    }
    Ok(())
}
impl Store {
    fn db(&self) -> Result<Connection> {
        Connection::open(self.root.join("models.sqlite")).map_err(|_| "disk")
    }
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root).map_err(|_| "disk")?;
        let this = Self {
            root: root.to_owned(),
            bundled: None,
        };
        this.db()?.execute_batch("CREATE TABLE IF NOT EXISTS models (
          id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE, path TEXT UNIQUE COLLATE NOCASE NOT NULL
        )").map_err(|_|"disk")?;
        Ok(this)
    }
    pub fn with_bundled(mut self, dir: Option<PathBuf>) -> Self {
        self.bundled = dir;
        self
    }
    pub fn register(&self, path: &Path) -> Result<()> {
        validate(path)?;
        if path
            .canonicalize()
            .map_err(|_| "model")?
            .starts_with(self.root.canonicalize().map_err(|_| "disk")?)
        {
            return Err("model");
        }
        self.db()?
            .execute(
                "INSERT OR IGNORE INTO models(path) VALUES(?1)",
                params![path.to_str().ok_or("model")?],
            )
            .map_err(|_| "disk")?;
        Ok(())
    }
    pub fn installed(&self) -> Result<Vec<Installed>> {
        let db = self.db()?;
        let mut stmt = db
            .prepare(
                "SELECT id,path,name IS NOT NULL,COALESCE(name,'') FROM models ORDER BY id DESC",
            )
            .map_err(|_| "disk")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Installed {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    managed: r.get(2)?,
                    name: r.get(3)?,
                })
            })
            .map_err(|_| "disk")?;
        let mut rows: Vec<Installed> = rows
            .collect::<rusqlite::Result<_>>()
            .map_err(|_| "disk")?;
        if let Some(dir) = &self.bundled {
            for item in CATALOG {
                if rows.iter().any(|row| row.name == item.name) {
                    continue;
                }
                let path = dir.join(item.name);
                if validate(&path).is_ok() {
                    rows.push(Installed {
                        id: 0,
                        path: path.display().to_string(),
                        managed: false,
                        name: item.name.to_owned(),
                    });
                }
            }
        }
        Ok(rows)
    }
    pub fn remove(&self, id: i64) -> Result<()> {
        // Bundled models (id 0) are not stored in the database and cannot be
        // removed through the manager.
        if id <= 0 {
            return Err("model");
        }
        let row = self
            .installed()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or("model")?;
        self.db()?
            .execute("DELETE FROM models WHERE id=?1", [id])
            .map_err(|_| "disk")?;
        if row.managed {
            self.clean(Path::new(&row.path))?;
        }
        Ok(())
    }
    fn clean(&self, path: &Path) -> Result<()> {
        if path.parent().and_then(Path::parent) != Some(&self.root) {
            return Err("disk");
        }
        let dir = path.parent().ok_or("disk")?;
        if !dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .starts_with("install-")
        {
            return Err("disk");
        }
        fs::remove_dir_all(dir).map_err(|_| "disk")
    }
}
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Serialize, Clone, Copy)]
pub struct Item {
    pub name: &'static str,
    pub size: u64,
    digest: &'static str,
}
pub const CATALOG: [Item; 2] = [
    Item {
        name: "vosk-model-small-ru-0.22",
        size: 46236750,
        digest: "961D5FF98A17F4AA6DE69864D0AA71FA5BAC682301D2B5D17A3F24C5C99A46D4",
    },
    Item {
        name: "vosk-model-small-en-us-0.15",
        size: 41205931,
        digest: "30F26242C4EB449F948E42CB302DD7A686CB29A3423A8367F99FF41780942498",
    },
];

fn item(name: &str) -> Result<Item> {
    CATALOG.into_iter().find(|i| i.name == name).ok_or("model")
}
fn system(tool: &str) -> Result<Command> {
    let mut command = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("runtime")?)
            .join("System32")
            .join(tool),
    );
    command
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}
impl Store {
    fn part(&self, i: Item) -> PathBuf {
        self.root.join(format!("{}.part", i.name))
    }
    pub fn bytes(&self, i: Item) -> u64 {
        self.part(i).metadata().map(|m| m.len()).unwrap_or(0)
    }
    pub fn install(&self, name: &str) -> Result<()> {
        let entry = item(name)?;
        let part = self.part(entry);
        use std::os::windows::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&part)
            .map_err(|_| "disk")?;
        let mut hash = Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = file.read(&mut buf).map_err(|_| "disk")?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
        }

        if self.bytes(entry) != entry.size
            || hash
                .finalize()
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<String>()
                != entry.digest
        {
            drop(file);
            fs::remove_file(part).map_err(|_| "disk")?;
            return Err("checksum");
        }
        let dir = tempfile::Builder::new()
            .prefix("install-")
            .tempdir_in(&self.root)
            .map_err(|_| "disk")?;
        let list = system("tar.exe")?
            .arg("-tf")
            .arg(&part)
            .stdout(Stdio::piped())
            .output()
            .map_err(|_| "runtime")?;
        if !list.status.success()
            || !String::from_utf8_lossy(&list.stdout).lines().all(|line| {
                line.starts_with(&format!("{name}/"))
                    && !line.contains([':', '\\'])
                    && !line.split('/').any(|p| p == "..")
            })
        {
            return Err("archive");
        }
        let status = system("tar.exe")?
            .arg("-xf")
            .arg(&part)
            .arg("-C")
            .arg(dir.path())
            .status()
            .map_err(|_| "runtime")?;
        if !status.success() {
            return Err("disk");
        }
        let path = dir.path().join(name);
        validate(&path)?;
        let old = self.installed()?.into_iter().find(|r| r.name == name);
        self.db()?
            .execute(
                "INSERT OR REPLACE INTO models(name,path) VALUES(?1,?2)",
                params![name, path.to_str().ok_or("model")?],
            )
            .map_err(|_| "disk")?;
        let _ = dir.keep();
        drop(file);
        let _ = fs::remove_file(part);
        if let Some(row) = old {
            let _ = self.clean(Path::new(&row.path));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Job {
    name: String,
    stop: Option<bool>,
    speed: u64,
    pub error: Option<&'static str>,
    verifying: bool,
}
#[derive(Clone, Default)]
pub struct Jobs(Arc<Mutex<Job>>);
#[derive(Serialize)]
pub struct Status {
    installed: Vec<Installed>,
    catalog: [Item; 2],
    bytes: Vec<u64>,
    pub active: String,
    pub error: Option<&'static str>,
    speed: u64,
    verifying: bool,
}

impl Store {
    pub fn status(&self, jobs: &Jobs) -> Result<Status> {
        let j = jobs.0.lock().map_err(|_| "busy")?;
        Ok(Status {
            installed: self.installed()?,
            catalog: CATALOG,
            bytes: CATALOG.iter().map(|&i| self.bytes(i)).collect(),
            active: j.name.clone(),
            error: j.error,
            speed: j.speed,
            verifying: j.verifying,
        })
    }
    pub fn control(&self, jobs: &Jobs, name: &str, action: &str) -> Result<()> {
        let entry = item(name)?;
        let mut j = jobs.0.lock().map_err(|_| "busy")?;
        if !j.name.is_empty() {
            if j.name != name || j.verifying || !matches!(action, "pause" | "cancel") {
                return Err("busy");
            }
            j.stop = Some(action == "cancel");
            return Ok(());
        }
        if action == "cancel" {
            if self.part(entry).exists() {
                fs::remove_file(self.part(entry)).map_err(|_| "disk")?;
            }
            *j = Job::default();
            return Ok(());
        }
        if action != "start" {
            return Err("action");
        }
        *j = Job {
            name: name.into(),
            ..Job::default()
        };
        let owned = jobs.clone();
        let store = Store {
            root: self.root.clone(),
            bundled: None,
        };
        std::thread::spawn(move || {
            let error = store.download(entry, &owned).err();
            if let Ok(mut j) = owned.0.lock() {
                *j = Job {
                    error,
                    ..Job::default()
                };
            }
        });
        Ok(())
    }
    /// Runs one curl download attempt from `url`; `Ok(true)` means the user
    /// cancelled it (and the partial file was removed), `Ok(false)` means the
    /// archive was fully downloaded.
    fn fetch(&self, entry: Item, url: &str, jobs: &Jobs, initial: u64, start: Instant) -> Result<bool> {
        let mut child = system("curl.exe")?
            .args([
                "-q",
                // GitHub release downloads redirect to another host.
                "-L",
                "--fail",
                "--proto",
                "=https",
                "--connect-timeout",
                "15",
                "--speed-limit",
                "1024",
                "--speed-time",
                "45",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(self.part(entry))
            .arg(url)
            .spawn()
            .map_err(|_| "runtime")?;
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let mut j = jobs.0.lock().map_err(|_| "busy")?;
            j.speed = (self.bytes(entry).saturating_sub(initial) as f64
                / start.elapsed().as_secs_f64()) as u64;
            if let Some(cancel) = j.stop {
                let _ = child.kill();
                let _ = child.wait();
                if cancel && self.part(entry).exists() {
                    fs::remove_file(self.part(entry)).map_err(|_| "disk")?;
                }
                return Ok(true);
            }
            if let Some(status) = child.try_wait().map_err(|_| "runtime")? {
                if status.success() {
                    return Ok(false);
                }
                return Err(if status.code() == Some(23) {
                    "disk"
                } else {
                    "network"
                });
            }
        }
    }
    fn download(&self, entry: Item, jobs: &Jobs) -> Result<()> {
        let start = Instant::now();
        let initial = self.bytes(entry);
        if initial < entry.size {
            let mut failure = None;
            for url in sources(entry.name) {
                match self.fetch(entry, &url, jobs, initial, start) {
                    Ok(true) => return Ok(()),
                    Ok(false) => {
                        failure = None;
                        break;
                    }
                    Err(error) if error == "disk" => return Err("disk"),
                    Err(error) => failure = Some(error),
                }
            }
            if let Some(error) = failure {
                return Err(error);
            }
        }
        jobs.0.lock().map_err(|_| "busy")?.verifying = true;
        self.install(entry.name)
    }
}

/// Download mirrors in order: the GitHub Releases mirror first (works where
/// alphacephei.com is unreachable), the official Vosk source second. The
/// archive checksum is verified the same way for both.
fn sources(name: &str) -> [String; 2] {
    [
        format!("https://github.com/DimonQuest/ScribaDemon/releases/download/models-v1/{name}.zip"),
        format!("https://alphacephei.com/vosk/models/{name}.zip"),
    ]
}

