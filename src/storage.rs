//! Where data lives and the small JSON stores (accounts, progress, test history).
//!
//! Data folder resolution:
//! 1. `BMTT_DATA_DIR` environment variable (tests, special setups);
//! 2. `<exe dir>/data` when it holds `panels.json` and is writable (portable copy);
//! 3. `%ProgramData%\BMTT-PanelTN`, seeded once from `<exe dir>/data` (installed in Program Files);
//! 4. during development: the nearest `content/` folder above the exe.

use crate::model::{read_json, write_json, PanelsFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct DataDir {
    pub root: PathBuf,
    /// Set when the data was copied from the read-only install folder.
    pub note: Option<String>,
}

impl DataDir {
    pub fn panels_file(&self) -> PathBuf {
        self.root.join("panels.json")
    }
    pub fn lessons_root(&self) -> PathBuf {
        self.root.join("lessons")
    }
    pub fn user_dir(&self) -> PathBuf {
        self.root.join("users")
    }
    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }
}

fn writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write-test");
    let ok = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

pub fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let p = e.path();
        let t = dst.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

fn shared_dir() -> PathBuf {
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    PathBuf::from(pd).join("BMTT-PanelTN")
}

/// Copies the bundled data into the shared folder: everything on first run, afterwards only
/// lessons that were never seeded before (new lessons of an update). Lessons edited, moved or
/// deleted by teachers are never touched again.
pub fn sync_bundle(bundled: &Path, shared: &Path) -> Result<(), String> {
    let manifest = shared.join("users").join("seeded.json");
    let first = !shared.join("panels.json").is_file();
    if first {
        copy_dir(bundled, shared).map_err(|e| format!("Không sao chép được dữ liệu sang {}: {e}", shared.display()))?;
    }
    let mut seeded: std::collections::BTreeSet<String> = read_json(&manifest).unwrap_or_default();
    let before = seeded.len();
    let lessons = bundled.join("lessons");
    for panel in std::fs::read_dir(&lessons).into_iter().flatten().flatten() {
        if !panel.path().is_dir() {
            continue;
        }
        let pname = panel.file_name().to_string_lossy().to_string();
        for lesson in std::fs::read_dir(panel.path()).into_iter().flatten().flatten() {
            if !lesson.path().join("lesson.json").is_file() {
                continue;
            }
            let lname = lesson.file_name().to_string_lossy().to_string();
            let key = format!("{pname}/{lname}");
            if seeded.contains(&key) {
                continue;
            }
            if !first {
                let mut target = shared.join("lessons").join(&pname).join(&lname);
                let mut k = 2;
                while target.exists() {
                    target = shared.join("lessons").join(&pname).join(format!("{lname}-moi{k}"));
                    k += 1;
                }
                copy_dir(&lesson.path(), &target).map_err(|e| e.to_string())?;
            }
            seeded.insert(key);
        }
    }
    if seeded.len() != before || first {
        write_json(&manifest, &seeded)?;
    }
    Ok(())
}

pub fn resolve_data_dir() -> Result<DataDir, String> {
    if let Ok(d) = std::env::var("BMTT_DATA_DIR") {
        let root = PathBuf::from(d);
        return Ok(DataDir { root, note: None });
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let bundled = exe_dir.join("data");
    if bundled.join("panels.json").is_file() {
        if writable(&bundled) {
            return Ok(DataDir { root: bundled, note: None });
        }
        let shared = shared_dir();
        sync_bundle(&bundled, &shared)?;
        return Ok(DataDir { root: shared.clone(), note: Some(format!("Dữ liệu dùng chung: {}", shared.display())) });
    }
    if shared_dir().join("panels.json").is_file() {
        return Ok(DataDir { root: shared_dir(), note: None });
    }
    let mut cur = exe_dir.as_path();
    loop {
        let c = cur.join("content");
        if c.join("panels.json").is_file() {
            return Ok(DataDir { root: c, note: Some("Chế độ phát triển: dùng thư mục content/".into()) });
        }
        match cur.parent() {
            Some(p) => cur = p,
            None => break,
        }
    }
    Err(format!("Không tìm thấy dữ liệu bài thí nghiệm (thiếu {}).", bundled.join("panels.json").display()))
}

pub fn load_panels(dd: &DataDir) -> Result<PanelsFile, String> {
    read_json(&dd.panels_file())
}

// ---------------------------------------------------------------- accounts

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Teacher {
    pub name: String,
    pub salt: String,
    pub hash: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Accounts {
    pub teachers: Vec<Teacher>,
}

fn hash_password(salt: &str, password: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(b"\x1f");
    h.update(password.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn new_salt() -> String {
    let v: [u8; 12] = rand::random();
    v.iter().map(|b| format!("{b:02x}")).collect()
}

impl Teacher {
    pub fn new(name: &str, password: &str) -> Self {
        let salt = new_salt();
        Self { name: name.trim().into(), hash: hash_password(&salt, password), salt }
    }
    pub fn verify(&self, password: &str) -> bool {
        hash_password(&self.salt, password) == self.hash
    }
}

impl Accounts {
    pub fn path(dd: &DataDir) -> PathBuf {
        dd.user_dir().join("accounts.json")
    }
    /// Loads accounts; on first run creates the teacher account of the old software (BMTT / 2023).
    pub fn load(dd: &DataDir) -> Self {
        let p = Self::path(dd);
        match read_json::<Accounts>(&p) {
            Ok(a) if !a.teachers.is_empty() => a,
            _ => {
                let a = Accounts { teachers: vec![Teacher::new("BMTT", "2023")] };
                let _ = write_json(&p, &a);
                a
            }
        }
    }
    pub fn save(&self, dd: &DataDir) -> Result<(), String> {
        write_json(&Self::path(dd), self)
    }
    pub fn check(&self, name: &str, password: &str) -> bool {
        self.teachers.iter().any(|t| t.name == name.trim() && t.verify(password))
    }
}

// ---------------------------------------------------------------- progress

/// Highest page reached per lesson folder, per student (same idea as the old .npy files).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Progress {
    #[serde(default)]
    pub lessons: BTreeMap<String, usize>,
}

fn safe_file_name(s: &str) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
        .collect();
    out = out.trim().to_string();
    if out.is_empty() {
        out = "_".into();
    }
    out
}

impl Progress {
    fn path(dd: &DataDir, panel: &str, user: &str, password: &str) -> PathBuf {
        // The password is part of the key like before, but only as a short hash.
        let key = if password.is_empty() { String::new() } else { format!("-{}", &hash_password("progress", password)[..8]) };
        dd.user_dir().join("progress").join(safe_file_name(panel)).join(format!("{}{}.json", safe_file_name(user), key))
    }
    pub fn load(dd: &DataDir, panel: &str, user: &str, password: &str) -> Self {
        read_json(&Self::path(dd, panel, user, password)).unwrap_or_default()
    }
    pub fn save(&self, dd: &DataDir, panel: &str, user: &str, password: &str) -> Result<(), String> {
        write_json(&Self::path(dd, panel, user, password), self)
    }
}

// ---------------------------------------------------------------- history

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestRecord {
    pub name: String,
    pub lesson: String,
    pub start: String,
    pub stop: String,
    pub score: usize,
    pub total: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct History {
    pub records: Vec<TestRecord>,
}

pub const HISTORY_LIMIT: usize = 5000;

impl History {
    pub fn path(dd: &DataDir) -> PathBuf {
        dd.user_dir().join("history.json")
    }
    pub fn load(dd: &DataDir) -> Self {
        read_json(&Self::path(dd)).unwrap_or_default()
    }
    /// Newest first.
    pub fn add(&mut self, r: TestRecord) {
        self.records.insert(0, r);
        self.records.truncate(HISTORY_LIMIT);
    }
    pub fn save(&self, dd: &DataDir) -> Result<(), String> {
        write_json(&Self::path(dd), self)
    }
}

pub fn now_string() -> String {
    // Same format as the old software: "%m/%d/%Y, %H:%M:%S"
    chrono::Local::now().format("%m/%d/%Y, %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_sync_keeps_teacher_changes() {
        let tmp = std::env::temp_dir().join(format!("bmtt-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let b = tmp.join("bundle");
        let s = tmp.join("shared");
        let l1 = b.join("lessons/P/01-a");
        std::fs::create_dir_all(&l1).unwrap();
        std::fs::write(b.join("panels.json"), b"{}").unwrap();
        std::fs::write(l1.join("lesson.json"), b"v1").unwrap();
        sync_bundle(&b, &s).unwrap();
        assert!(s.join("lessons/P/01-a/lesson.json").is_file());
        // teacher edits and deletes, bundle gets a new lesson
        std::fs::write(s.join("lessons/P/01-a/lesson.json"), b"edited").unwrap();
        std::fs::create_dir_all(b.join("lessons/P/02-b")).unwrap();
        std::fs::write(b.join("lessons/P/02-b/lesson.json"), b"new").unwrap();
        sync_bundle(&b, &s).unwrap();
        assert_eq!(std::fs::read(s.join("lessons/P/01-a/lesson.json")).unwrap(), b"edited");
        assert!(s.join("lessons/P/02-b/lesson.json").is_file());
        std::fs::remove_dir_all(s.join("lessons/P/02-b")).unwrap();
        sync_bundle(&b, &s).unwrap();
        assert!(!s.join("lessons/P/02-b").exists(), "deleted lessons stay deleted");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn password_hash_roundtrip() {
        let t = Teacher::new("BMTT", "2023");
        assert!(t.verify("2023"));
        assert!(!t.verify("2024"));
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_file_name("Lại Tiến Đệ"), "Lại Tiến Đệ");
        assert_eq!(safe_file_name("a/b:c"), "a_b_c");
    }
}
