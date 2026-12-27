use crate::profile;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const SNAPSHOT_FILE: &str = "profile-state.json";
const PROFILE_STATE_DIR: &str = "profile-state";
const SYNC_STATE_FILE: &str = "sync-check-state.json";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to `path` atomically: a uniquely named temporary file in the
/// same directory is written, flushed to disk, given the existing file's
/// permissions and then renamed over the destination. A reader never sees a
/// half-written file, and a failed write leaves the original untouched.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| format!("Path has no parent folder: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let name = path
        .file_name()
        .ok_or_else(|| format!("Path has no file name: {}", path.display()))?
        .to_string_lossy();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".{name}.tmp-{}-{stamp}-{counter}",
        std::process::id()
    ));
    let existing_permissions = fs::metadata(path).ok().map(|meta| meta.permissions());

    let result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| format!("Could not create temporary file {}: {error}", temp.display()))?;
        file.write_all(bytes)
            .map_err(|error| format!("Could not write {}: {error}", temp.display()))?;
        file.flush()
            .map_err(|error| format!("Could not flush {}: {error}", temp.display()))?;
        file.sync_all()
            .map_err(|error| format!("Could not sync {}: {error}", temp.display()))?;
        if let Some(permissions) = existing_permissions {
            fs::set_permissions(&temp, permissions).map_err(|error| {
                format!("Could not preserve permissions for {}: {error}", path.display())
            })?;
        }
        fs::rename(&temp, path)
            .map_err(|error| format!("Could not replace {}: {error}", path.display()))?;
        // Best effort: make the rename durable too.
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

/// A bang as it was selected the last time Chromify applied the list.
/// Kept even after the keyword disappears from Chrome so it can be restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotBang {
    pub id: String,
    pub keyword: String,
    pub name: String,
    pub url: String,
    pub builtin: bool,
}

/// The four-position Chrome resource mode. `Off` is the default and removes
/// every resource policy Chromify knows about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceMode {
    #[default]
    Off,
    Auto,
    Eco,
    Max,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub policies: Vec<String>,
    pub bangs: Vec<SnapshotBang>,
    #[serde(default)]
    pub resource_mode: ResourceMode,
    pub updated_at: i64,
}

/// Bang selection for one validated Chrome profile. Policies and resource
/// mode intentionally remain in the global `profile-state.json` file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileBangsSnapshot {
    #[serde(default)]
    bangs: Vec<SnapshotBang>,
    #[serde(default)]
    updated_at: i64,
}

/// Bookkeeping for the background check: the fingerprint of the last
/// discrepancy Chromify already notified about.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub last_fingerprint: Option<String>,
    pub last_notified_at: Option<i64>,
}

pub fn config_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("CHROMIFY_CONFIG_DIR") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create config folder: {error}"))?;
        return Ok(dir);
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let dir = PathBuf::from(home).join(".config").join("chromify");
    fs::create_dir_all(&dir).map_err(|error| format!("Could not create config folder: {error}"))?;
    Ok(dir)
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0)
}

fn read_global_snapshot(config: &Path) -> Snapshot {
    fs::read_to_string(config.join(SNAPSHOT_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn profile_bangs_path(config: &Path, profile_dir: &str) -> Result<PathBuf, String> {
    if !profile::profile_dir_name(profile_dir) {
        return Err(format!(
            "Invalid Chrome profile folder name for bangs state: {profile_dir:?}"
        ));
    }
    Ok(config
        .join(PROFILE_STATE_DIR)
        .join(format!("{profile_dir}.json")))
}

/// Loads bangs for one profile. The old global file is consulted only for
/// `Default`; another profile can never inherit its keywords or row IDs.
pub fn load_bangs(config: &Path, profile_dir: &str) -> Result<Vec<SnapshotBang>, String> {
    let path = profile_bangs_path(config, profile_dir)?;
    match fs::read(&path) {
        Ok(bytes) => {
            if let Ok(snapshot) = serde_json::from_slice::<ProfileBangsSnapshot>(&bytes) {
                return Ok(snapshot.bangs);
            }
            // Also accept a bare array if a future/older per-profile writer
            // used that simpler representation.
            serde_json::from_slice::<Vec<SnapshotBang>>(&bytes)
                .map_err(|error| format!("Could not read bangs state for {profile_dir}: {error}"))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if profile_dir == "Default" {
                // Backward-compatible migration/fallback for the old global
                // snapshot. It is deliberately not used for other profiles.
                Ok(read_global_snapshot(config).bangs)
            } else {
                Ok(Vec::new())
            }
        }
        Err(error) => Err(format!(
            "Could not read bangs state for {profile_dir}: {error}"
        )),
    }
}

fn save_bangs(
    config: &Path,
    profile_dir: &str,
    bangs: Vec<SnapshotBang>,
) -> Result<(), String> {
    let snapshot = ProfileBangsSnapshot {
        bangs,
        updated_at: now_secs(),
    };
    let path = profile_bangs_path(config, profile_dir)?;
    let raw = serde_json::to_string_pretty(&snapshot)
        .map_err(|error| format!("Could not encode bangs state for {profile_dir}: {error}"))?;
    write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save bangs state for {profile_dir}: {error}"))
}

/// Updates the bang snapshot belonging to exactly one profile.
pub fn update_bangs_for_profile(
    config: &Path,
    profile_dir: &str,
    bangs: Vec<SnapshotBang>,
) -> Result<(), String> {
    save_bangs(config, profile_dir, bangs)
}

/// Loads the global snapshot for policies/resource mode. For compatibility,
/// its `bangs` field reflects `Default`; new profile-aware callers should use
/// `load_bangs` with an explicit validated profile name.
pub fn load(config: &Path) -> Snapshot {
    let mut snapshot = read_global_snapshot(config);
    if let Ok(bangs) = load_bangs(config, "Default") {
        snapshot.bangs = bangs;
    }
    snapshot
}

pub fn save(config: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let path = config.join(SNAPSHOT_FILE);
    let raw = serde_json::to_string_pretty(snapshot)
        .map_err(|error| format!("Could not encode the snapshot: {error}"))?;
    write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save the snapshot: {error}"))?;
    // Preserve the old `save` API for Default while keeping the new per-profile
    // representation authoritative for profile-aware operations.
    save_bangs(config, "Default", snapshot.bangs.clone())
}

/// Compatibility wrapper: the old global bangs update belongs to `Default`.
pub fn update_bangs(config: &Path, bangs: Vec<SnapshotBang>) -> Result<(), String> {
    update_bangs_for_profile(config, "Default", bangs)
}

pub fn update_policies(config: &Path, policies: Vec<String>) -> Result<(), String> {
    let mut snapshot = load(config);
    snapshot.policies = policies;
    snapshot.updated_at = now_secs();
    save(config, &snapshot)
}

pub fn load_resource_mode(config: &Path) -> ResourceMode {
    load(config).resource_mode
}

pub fn save_resource_mode(config: &Path, mode: ResourceMode) -> Result<(), String> {
    let mut snapshot = load(config);
    snapshot.resource_mode = mode;
    snapshot.updated_at = now_secs();
    save(config, &snapshot)
}

pub fn load_sync_state(config: &Path) -> SyncState {
    fs::read_to_string(config.join(SYNC_STATE_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_sync_state(config: &Path, state: &SyncState) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(state)
        .map_err(|error| format!("Could not encode the sync state: {error}"))?;
    write_atomic(&config.join(SYNC_STATE_FILE), raw.as_bytes())
        .map_err(|error| format!("Could not save the sync state: {error}"))
}

pub fn clear_sync_state(config: &Path) -> Result<(), String> {
    let path = config.join(SYNC_STATE_FILE);
    if path.is_file() {
        fs::remove_file(path)
            .map_err(|error| format!("Could not remove the sync state: {error}"))?;
    }
    Ok(())
}

/// A stable fingerprint for a set of missing keywords.
pub fn fingerprint<'a>(keywords: impl IntoIterator<Item = &'a str>) -> String {
    let mut list: Vec<&str> = keywords.into_iter().collect();
    list.sort_unstable();
    list.dedup();
    list.join("|")
}

/// True when this discrepancy has not already produced a notification.
pub fn should_notify(previous: Option<&str>, current: &str) -> bool {
    !current.is_empty() && previous != Some(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "chromify-state-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn bang(keyword: &str) -> SnapshotBang {
        SnapshotBang {
            id: keyword.trim_start_matches('!').to_string(),
            keyword: keyword.to_string(),
            name: "Test".to_string(),
            url: "https://example.com/?q={searchTerms}".to_string(),
            builtin: true,
        }
    }

    #[test]
    fn snapshot_round_trips_and_updates_independently() {
        let config = temp_config("roundtrip");
        update_bangs(&config, vec![bang("!yt")]).unwrap();
        update_policies(&config, vec!["lens".to_string()]).unwrap();

        let snapshot = load(&config);
        assert_eq!(snapshot.bangs.len(), 1);
        assert_eq!(snapshot.bangs[0].keyword, "!yt");
        assert_eq!(snapshot.policies, vec!["lens".to_string()]);
        assert!(snapshot.updated_at > 0);

        update_policies(&config, Vec::new()).unwrap();
        let snapshot = load(&config);
        assert!(snapshot.policies.is_empty());
        assert_eq!(snapshot.bangs.len(), 1, "bangs survive a policy update");

        let _ = fs::remove_dir_all(&config);
    }

    #[test]
    fn resource_mode_round_trips_and_defaults_to_off() {
        let config = temp_config("resource-mode");
        assert_eq!(load_resource_mode(&config), ResourceMode::Off);

        save_resource_mode(&config, ResourceMode::Eco).unwrap();
        assert_eq!(load_resource_mode(&config), ResourceMode::Eco);

        // Other snapshot fields are preserved when the mode changes.
        update_bangs(&config, vec![bang("!yt")]).unwrap();
        save_resource_mode(&config, ResourceMode::Max).unwrap();
        let snapshot = load(&config);
        assert_eq!(snapshot.resource_mode, ResourceMode::Max);
        assert_eq!(snapshot.bangs.len(), 1);

        let raw = fs::read_to_string(config.join(SNAPSHOT_FILE)).unwrap();
        assert!(raw.contains("\"resourceMode\": \"max\""));

        // Old snapshots without the field still load.
        fs::write(config.join(SNAPSHOT_FILE), r#"{"policies":[],"bangs":[]}"#).unwrap();
        assert_eq!(load_resource_mode(&config), ResourceMode::Off);

        let _ = fs::remove_dir_all(&config);
    }

    #[test]
    fn fingerprint_is_order_independent_and_deduplicated() {
        assert_eq!(fingerprint(["!yt", "!gh", "!yt"]), "!gh|!yt");
        assert_eq!(fingerprint(Vec::<&str>::new()), "");
    }

    #[test]
    fn notification_is_suppressed_only_for_the_same_discrepancy() {
        assert!(should_notify(None, "!yt"));
        assert!(should_notify(Some("!gh"), "!yt"));
        assert!(!should_notify(Some("!yt"), "!yt"));
        assert!(!should_notify(Some("!yt"), ""));
    }

    #[test]
    fn atomic_write_replaces_contents_and_leaves_no_temp_files() {
        let config = temp_config("atomic");
        let path = config.join("own.json");
        write_atomic(&path, b"first").unwrap();
        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");

        let leftovers: Vec<String> = fs::read_dir(&config)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
        let _ = fs::remove_dir_all(&config);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_preserves_existing_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let config = temp_config("atomic-mode");
        let path = config.join("own.json");
        fs::write(&path, b"old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        write_atomic(&path, b"new").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(&config);
    }
}
