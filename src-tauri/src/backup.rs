use crate::profile::{self, ActiveProfile};
use crate::{chrome, state};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PREFERENCES_BACKUP: &str = "Preferences.bak";
pub const WEB_DATA_BACKUP: &str = "Web Data.bak";
const META_FILE: &str = "backup.json";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMeta {
    pub profile_name: String,
    pub profile_dir: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub preferences_available: bool,
    pub web_data_available: bool,
    pub chrome_running: bool,
    pub profile_name: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    pub preferences_restored: bool,
    pub web_data_restored: bool,
    pub safety_backup: Option<String>,
}

/// A validated SQLite snapshot in a throwaway folder. The folder is removed
/// when the value is dropped.
pub struct Snapshot {
    dir: PathBuf,
    pub db: PathBuf,
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0)
}

fn validated_dir(selected: &ActiveProfile) -> Result<&str, String> {
    if !profile::profile_dir_name(&selected.dir) {
        return Err(format!(
            "Refusing to use an invalid Chrome profile folder: {}",
            selected.dir
        ));
    }
    Ok(&selected.dir)
}

/// `~/.config/chromify/backups/<validated profile dir>`.
pub fn dir_for(config: &Path, selected: &ActiveProfile) -> Result<PathBuf, String> {
    Ok(config
        .join("backups")
        .join(validated_dir(selected)?))
}

/// Path to one backup file for the selected profile. Does not create folders.
pub fn file_for(config: &Path, selected: &ActiveProfile, name: &str) -> Result<PathBuf, String> {
    Ok(dir_for(config, selected)?.join(name))
}

fn ensure_meta(dir: &Path, selected: &ActiveProfile) -> Result<(), String> {
    let path = dir.join(META_FILE);
    if path.is_file() {
        return Ok(());
    }
    let meta = BackupMeta {
        profile_name: selected.name.clone(),
        profile_dir: selected.dir.clone(),
        created_at: now_secs(),
    };
    let raw = serde_json::to_string_pretty(&meta)
        .map_err(|error| format!("Could not encode backup metadata: {error}"))?;
    state::write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save backup metadata: {error}"))
}

fn ensure_dir(config: &Path, selected: &ActiveProfile) -> Result<PathBuf, String> {
    let dir = dir_for(config, selected)?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create backup folder {}: {error}", dir.display()))?;
    ensure_meta(&dir, selected)?;
    Ok(dir)
}

pub fn preferences_available(config: &Path, selected: &ActiveProfile) -> bool {
    file_for(config, selected, PREFERENCES_BACKUP)
        .map(|path| path.is_file())
        .unwrap_or(false)
}

pub fn web_data_available(config: &Path, selected: &ActiveProfile) -> bool {
    file_for(config, selected, WEB_DATA_BACKUP)
        .map(|path| path.is_file())
        .unwrap_or(false)
}

pub fn status_for(config: &Path, selected: &ActiveProfile) -> BackupStatus {
    BackupStatus {
        preferences_available: preferences_available(config, selected),
        web_data_available: web_data_available(config, selected),
        chrome_running: chrome_running(),
        profile_name: selected.name.clone(),
    }
}

/// Keeps the first Preferences backup for this profile. Later changes never
/// overwrite it, so the backup always represents the earliest saved state.
pub fn ensure_preferences_backup(
    config: &Path,
    selected: &ActiveProfile,
    source: &Path,
) -> Result<PathBuf, String> {
    let dir = ensure_dir(config, selected)?;
    let backup = dir.join(PREFERENCES_BACKUP);
    if backup.is_file() {
        return Ok(backup);
    }
    if !source.is_file() {
        return Err("Chrome's Preferences file was not found.".to_string());
    }
    let bytes = fs::read(source)
        .map_err(|error| format!("Could not read Chrome's Preferences: {error}"))?;
    // Never store a broken JSON snapshot as a restore point.
    serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|error| format!("Chrome's Preferences file is not valid JSON: {error}"))?;
    state::write_atomic(&backup, &bytes)
        .map_err(|error| format!("Could not back up Chrome's Preferences: {error}"))?;
    Ok(backup)
}

fn quote_sql_string(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn sqlite3_output(db: &Path, sql: &str) -> Result<String, String> {
    let output = Command::new("/usr/bin/sqlite3")
        .args(["-batch"])
        .arg(db)
        .arg(sql)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("Could not start sqlite3: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "sqlite3: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Checks that a database is a complete, readable SQLite file that contains
/// Chrome's `keywords` table. Used before trusting any backup or snapshot.
pub fn validate_web_data(db: &Path) -> Result<(), String> {
    if !db.is_file() {
        return Err(format!("Web Data backup not found at {}", db.display()));
    }
    let integrity = sqlite3_output(db, "PRAGMA integrity_check;")?;
    if integrity.trim() != "ok" {
        return Err(format!(
            "Web Data failed the SQLite integrity check: {}",
            integrity.trim()
        ));
    }
    let table = sqlite3_output(
        db,
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='keywords';",
    )?;
    if table.trim() != "1" {
        return Err("Web Data has no keywords table.".to_string());
    }
    Ok(())
}

/// Copies a live SQLite database with the Online Backup API (the sqlite3
/// `.backup` command), validates the copy, then atomically renames it into
/// place. Unlike copying the file bytes this is consistent even while Chrome
/// has the database open in WAL mode.
pub fn sqlite_backup(source: &Path, dest: &Path) -> Result<(), String> {
    if !source.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    let parent = dest
        .parent()
        .ok_or_else(|| format!("Backup path has no parent folder: {}", dest.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".webdata-backup-{}-{}-{counter}",
        std::process::id(),
        now_nanos()
    ));

    let result = (|| -> Result<(), String> {
        let command = format!(".backup {}", quote_sql_string(&temp.to_string_lossy()));
        let output = Command::new("/usr/bin/sqlite3")
            .args(["-batch"])
            .arg(source)
            .arg(&command)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Could not start sqlite3: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "Could not back up Web Data with SQLite: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        // Flush the snapshot before it becomes the destination.
        if let Ok(file) = fs::File::open(&temp) {
            let _ = file.sync_all();
        }
        validate_web_data(&temp)?;
        fs::rename(&temp, dest)
            .map_err(|error| format!("Could not store Web Data backup: {error}"))?;
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Keeps the first valid Web Data backup for this profile. An existing corrupt
/// file is preserved under a timestamped name instead of being silently lost.
pub fn ensure_web_data_backup(
    config: &Path,
    selected: &ActiveProfile,
    source: &Path,
) -> Result<PathBuf, String> {
    let dir = ensure_dir(config, selected)?;
    let backup = dir.join(WEB_DATA_BACKUP);
    if backup.is_file() {
        if validate_web_data(&backup).is_ok() {
            return Ok(backup);
        }
        let stamp = now_secs();
        let corrupt = dir.join(format!("Web Data.bak.corrupt-{stamp}"));
        fs::rename(&backup, &corrupt)
            .map_err(|error| format!("Could not set aside the corrupt Web Data backup: {error}"))?;
    }
    if !source.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    sqlite_backup(source, &backup)?;
    Ok(backup)
}

/// Creates a consistent, validated snapshot of `source` in a temporary folder.
pub fn snapshot_web_data(source: &Path) -> Result<Snapshot, String> {
    if !source.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    let dir = std::env::temp_dir().join(format!(
        "chromify-webdata-{}-{}-{}",
        std::process::id(),
        now_nanos(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create a temp folder: {error}"))?;
    let db = dir.join("Web Data");
    if let Err(error) = sqlite_backup(source, &db) {
        let _ = fs::remove_dir_all(&dir);
        return Err(error);
    }
    Ok(Snapshot { dir, db })
}

fn isolated() -> bool {
    std::env::var_os("CHROMIFY_CHROME_ROOT").is_some()
}

fn chrome_running() -> bool {
    !isolated() && chrome::is_running()
}

fn chrome_root() -> Result<PathBuf, String> {
    if let Some(root) = std::env::var_os("CHROMIFY_CHROME_ROOT") {
        return Ok(PathBuf::from(root));
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("Google")
        .join("Chrome"))
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove_web_data_sidecars(db: &Path) -> Result<(), String> {
    for suffix in ["-wal", "-shm"] {
        let path = sidecar(db, suffix);
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "Could not remove stale {} after restore: {error}",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

/// Restores Preferences and Web Data for `selected` from its per-profile
/// backups. Before overwriting anything, a timestamped safety copy of the
/// current files is written next to the backups.
pub fn restore_at(
    root: &Path,
    config: &Path,
    selected: &ActiveProfile,
) -> Result<RestoreOutcome, String> {
    let dir = dir_for(config, selected)?;
    let pref_backup = dir.join(PREFERENCES_BACKUP);
    let web_backup = dir.join(WEB_DATA_BACKUP);
    let has_pref = pref_backup.is_file();
    let has_web = web_backup.is_file();
    if !has_pref && !has_web {
        return Err(format!(
            "No backup found for profile “{}”.",
            selected.name
        ));
    }

    // Validate every backup we are about to use before touching live files.
    let pref_bytes = if has_pref {
        let bytes = fs::read(&pref_backup)
            .map_err(|error| format!("Could not read the Preferences backup: {error}"))?;
        serde_json::from_slice::<serde_json::Value>(&bytes)
            .map_err(|error| format!("The Preferences backup is not valid JSON: {error}"))?;
        Some(bytes)
    } else {
        None
    };
    if has_web {
        validate_web_data(&web_backup)?;
    }

    let profile_dir = selected.path(root);
    let live_pref = profile_dir.join("Preferences");
    let live_web = profile_dir.join("Web Data");

    // Preliminary backup of the current state so a restore can itself be undone.
    let safety_dir = dir.join(format!("safety-{}", now_nanos()));
    let mut safety_used = false;
    fs::create_dir_all(&safety_dir)
        .map_err(|error| format!("Could not create a safety backup folder: {error}"))?;
    if live_pref.is_file() {
        let bytes = fs::read(&live_pref)
            .map_err(|error| format!("Could not back up the current Preferences: {error}"))?;
        state::write_atomic(&safety_dir.join("Preferences"), &bytes)
            .map_err(|error| format!("Could not save the current Preferences safety copy: {error}"))?;
        safety_used = true;
    }
    if live_web.is_file() {
        sqlite_backup(&live_web, &safety_dir.join("Web Data"))
            .map_err(|error| format!("Could not back up the current Web Data: {error}"))?;
        safety_used = true;
    }
    let safety = if safety_used {
        let meta = BackupMeta {
            profile_name: selected.name.clone(),
            profile_dir: selected.dir.clone(),
            created_at: now_secs(),
        };
        let raw = serde_json::to_string_pretty(&meta)
            .map_err(|error| format!("Could not encode safety backup metadata: {error}"))?;
        let _ = state::write_atomic(&safety_dir.join(META_FILE), raw.as_bytes());
        Some(safety_dir.to_string_lossy().into_owned())
    } else {
        let _ = fs::remove_dir(safety_dir);
        None
    };

    let preferences_restored = if let Some(bytes) = pref_bytes {
        state::write_atomic(&live_pref, &bytes)
            .map_err(|error| format!("Could not restore Chrome's Preferences: {error}"))?;
        true
    } else {
        false
    };

    let web_data_restored = if has_web {
        let bytes = fs::read(&web_backup)
            .map_err(|error| format!("Could not read the Web Data backup: {error}"))?;
        state::write_atomic(&live_web, &bytes)
            .map_err(|error| format!("Could not restore Chrome's Web Data: {error}"))?;
        remove_web_data_sidecars(&live_web)?;
        true
    } else {
        false
    };

    Ok(RestoreOutcome {
        preferences_restored,
        web_data_restored,
        safety_backup: safety,
    })
}

#[tauri::command]
pub fn backup_status(profile_dir: Option<String>) -> Result<BackupStatus, String> {
    let root = chrome_root()?;
    let config = state::config_dir()?;
    let selected = profile::select(&root, profile_dir.as_deref());
    Ok(status_for(&config, &selected))
}

#[tauri::command]
pub fn restore_from_backup(profile_dir: Option<String>) -> Result<RestoreOutcome, String> {
    if chrome_running() {
        return Err("Chrome is running. Quit it before restoring from backup.".to_string());
    }
    let root = chrome_root()?;
    let config = state::config_dir()?;
    let selected = profile::select(&root, profile_dir.as_deref());
    restore_at(&root, &config, &selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = "CREATE TABLE keywords (id INTEGER PRIMARY KEY, short_name VARCHAR NOT NULL, keyword VARCHAR NOT NULL, url VARCHAR NOT NULL, sync_guid VARCHAR);";

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "chromify-backup-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("chrome");
        let config = base.join("config");
        fs::create_dir_all(root.join("Default")).unwrap();
        fs::create_dir_all(root.join("Profile 1")).unwrap();
        fs::create_dir_all(&config).unwrap();
        (base, root, config)
    }

    fn profile_fixture(base: &Path, root: &Path, dir: &str, name: &str, keyword: &str) {
        let path = root.join(dir);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("Preferences"),
            serde_json::json!({"profile": {"name": name}, "marker": keyword}).to_string(),
        )
        .unwrap();
        let db = path.join("Web Data");
        sqlite3_output(&db, &format!("{SCHEMA} INSERT INTO keywords (keyword, short_name, url, sync_guid) VALUES ('{keyword}', 'n', 'https://example.com/?q={{searchTerms}}', 'g');")).unwrap();
        let _ = base;
    }

    fn select(dir: &str, name: &str) -> ActiveProfile {
        ActiveProfile {
            dir: dir.to_string(),
            name: name.to_string(),
        }
    }

    #[test]
    fn two_profiles_get_independent_backup_folders_and_metadata() {
        let (base, root, config) = fixture("two-profiles");
        profile_fixture(&base, &root, "Default", "Main", "!default");
        profile_fixture(&base, &root, "Profile 1", "Work", "!work");

        let default = select("Default", "Main");
        let work = select("Profile 1", "Work");

        let def_pref = ensure_preferences_backup(
            &config,
            &default,
            &root.join("Default").join("Preferences"),
        )
        .unwrap();
        let work_pref = ensure_preferences_backup(
            &config,
            &work,
            &root.join("Profile 1").join("Preferences"),
        )
        .unwrap();
        let def_web =
            ensure_web_data_backup(&config, &default, &root.join("Default").join("Web Data"))
                .unwrap();
        let work_web =
            ensure_web_data_backup(&config, &work, &root.join("Profile 1").join("Web Data"))
                .unwrap();

        assert_eq!(def_pref, config.join("backups/Default/Preferences.bak"));
        assert_eq!(def_web, config.join("backups/Default/Web Data.bak"));
        assert_eq!(work_pref, config.join("backups/Profile 1/Preferences.bak"));
        assert_eq!(work_web, config.join("backups/Profile 1/Web Data.bak"));
        assert_ne!(def_web, work_web);

        assert!(fs::read_to_string(&def_pref).unwrap().contains("!default"));
        assert!(fs::read_to_string(&work_pref).unwrap().contains("!work"));
        let def_rows = sqlite3_output(&def_web, "SELECT keyword FROM keywords;").unwrap();
        let work_rows = sqlite3_output(&work_web, "SELECT keyword FROM keywords;").unwrap();
        assert_eq!(def_rows.trim(), "!default");
        assert_eq!(work_rows.trim(), "!work");

        let def_meta: BackupMeta = serde_json::from_str(
            &fs::read_to_string(config.join("backups/Default/backup.json")).unwrap(),
        )
        .unwrap();
        let work_meta: BackupMeta = serde_json::from_str(
            &fs::read_to_string(config.join("backups/Profile 1/backup.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(def_meta.profile_name, "Main");
        assert_eq!(def_meta.profile_dir, "Default");
        assert_eq!(work_meta.profile_name, "Work");
        assert!(def_meta.created_at > 0 && work_meta.created_at > 0);

        // Availability is reported per profile.
        assert!(preferences_available(&config, &default));
        assert!(!preferences_available(&config, &select("Profile 2", "Other")));

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn backup_keeps_first_snapshot_and_rejects_broken_source() {
        let (base, root, config) = fixture("first");
        profile_fixture(&base, &root, "Default", "Main", "!first");
        let selected = select("Default", "Main");
        let source_pref = root.join("Default").join("Preferences");
        let source_web = root.join("Default").join("Web Data");

        let pref = ensure_preferences_backup(&config, &selected, &source_pref).unwrap();
        let web = ensure_web_data_backup(&config, &selected, &source_web).unwrap();
        let first_pref = fs::read(&pref).unwrap();

        fs::write(&source_pref, r#"{"marker":"!second"}"#).unwrap();
        sqlite3_output(&source_web, "UPDATE keywords SET keyword='!second';").unwrap();
        ensure_preferences_backup(&config, &selected, &source_pref).unwrap();
        ensure_web_data_backup(&config, &selected, &source_web).unwrap();

        assert_eq!(fs::read(&pref).unwrap(), first_pref);
        assert_eq!(
            sqlite3_output(&web, "SELECT keyword FROM keywords;")
                .unwrap()
                .trim(),
            "!first"
        );

        let broken = base.join("broken-prefs");
        fs::write(&broken, b"not json").unwrap();
        let broken_profile = select("Profile 1", "Work");
        assert!(ensure_preferences_backup(&config, &broken_profile, &broken).is_err());

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn restore_replaces_live_files_and_keeps_a_safety_backup() {
        let (base, root, config) = fixture("restore");
        profile_fixture(&base, &root, "Default", "Main", "!original");
        let selected = select("Default", "Main");
        let source_pref = root.join("Default").join("Preferences");
        let source_web = root.join("Default").join("Web Data");
        ensure_preferences_backup(&config, &selected, &source_pref).unwrap();
        ensure_web_data_backup(&config, &selected, &source_web).unwrap();

        let changed_pref = r#"{"marker":"!changed"}"#;
        fs::write(&source_pref, changed_pref).unwrap();
        sqlite3_output(&source_web, "UPDATE keywords SET keyword='!changed';").unwrap();
        let wal = sidecar(&source_web, "-wal");
        fs::write(&wal, b"stale wal").unwrap();

        let outcome = restore_at(&root, &config, &selected).unwrap();
        assert!(outcome.preferences_restored);
        assert!(outcome.web_data_restored);
        assert!(fs::read_to_string(&source_pref).unwrap().contains("!original"));
        assert_eq!(
            sqlite3_output(&source_web, "SELECT keyword FROM keywords;")
                .unwrap()
                .trim(),
            "!original"
        );
        assert!(!wal.exists(), "stale WAL sidecar must not survive restore");

        let safety = PathBuf::from(outcome.safety_backup.unwrap());
        assert!(safety.starts_with(config.join("backups/Default")));
        assert_eq!(
            fs::read_to_string(safety.join("Preferences")).unwrap(),
            changed_pref
        );
        assert_eq!(
            sqlite3_output(&safety.join("Web Data"), "SELECT keyword FROM keywords;")
                .unwrap()
                .trim(),
            "!changed"
        );

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn restore_rejects_missing_or_corrupt_backups_without_touching_live_files() {
        let (base, root, config) = fixture("restore-bad");
        profile_fixture(&base, &root, "Default", "Main", "!live");
        let selected = select("Default", "Main");
        let live = fs::read(root.join("Default").join("Preferences")).unwrap();

        assert!(restore_at(&root, &config, &selected).is_err());

        let dir = dir_for(&config, &selected).unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(PREFERENCES_BACKUP), b"{broken").unwrap();
        assert!(restore_at(&root, &config, &selected).is_err());
        assert_eq!(fs::read(root.join("Default").join("Preferences")).unwrap(), live);

        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn snapshot_is_consistent_and_is_removed_on_drop() {
        let (base, root, _config) = fixture("snapshot");
        profile_fixture(&base, &root, "Default", "Main", "!snap");
        let source = root.join("Default").join("Web Data");
        let temp_dir;
        {
            let snapshot = snapshot_web_data(&source).unwrap();
            temp_dir = snapshot.db.clone();
            assert_eq!(
                sqlite3_output(&snapshot.db, "SELECT keyword FROM keywords;")
                    .unwrap()
                    .trim(),
                "!snap"
            );
            validate_web_data(&snapshot.db).unwrap();
        }
        assert!(!temp_dir.exists(), "snapshot temp folder must be removed");

        let missing = base.join("missing");
        assert!(snapshot_web_data(&missing).is_err());
        let _ = fs::remove_dir_all(base);
    }
}
