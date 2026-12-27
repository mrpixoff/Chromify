use crate::profile;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const SNAPSHOT_FILE: &str = "profile-state.json";
const PROFILE_STATE_DIR: &str = "profile-state";
const SYNC_STATE_FILE: &str = "sync-check-state.json";
const STATE_LOCK_FILE: &str = ".state.lock";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static STATE_MUTEX: Mutex<()> = Mutex::new(());

#[cfg(unix)]
use std::os::fd::AsRawFd;

struct StateFileLock {
    _file: fs::File,
}

impl StateFileLock {
    fn acquire(config: &Path) -> Result<Self, String> {
        fs::create_dir_all(config)
            .map_err(|error| format!("Could not create state folder: {error}"))?;
        let path = config.join(STATE_LOCK_FILE);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|error| format!("Could not open state lock {}: {error}", path.display()))?;
        #[cfg(unix)]
        {
            // Lock a stable sidecar inode, not profile-state.json: atomic
            // replacement would otherwise leave other processes locking an
            // old inode.
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
                return Err(format!(
                    "Could not lock state file {}: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                ));
            }
        }
        Ok(Self { _file: file })
    }
}

impl Drop for StateFileLock {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            libc::flock(self._file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

pub(crate) fn with_state_lock<T>(
    config: &Path,
    operation: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let _mutex = STATE_MUTEX
        .lock()
        .map_err(|_| "The state mutex is poisoned.".to_string())?;
    let _file = StateFileLock::acquire(config)?;
    operation()
}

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
    let existing_permissions = match fs::metadata(path) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(format!(
                "Could not inspect existing state file {}: {error}",
                path.display()
            ))
        }
    };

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
        // Make the rename durable too; a durability failure must not be
        // hidden behind a successful return.
        let dir = fs::File::open(parent)
            .map_err(|error| format!("Could not open state folder {}: {error}", parent.display()))?;
        dir.sync_all()
            .map_err(|error| format!("Could not sync state folder {}: {error}", parent.display()))?;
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

fn read_global_snapshot_checked(config: &Path) -> Result<Snapshot, String> {
    let path = config.join(SNAPSHOT_FILE);
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("Could not read state snapshot {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Snapshot::default()),
        Err(error) => Err(format!("Could not read state snapshot {}: {error}", path.display())),
    }
}

fn read_global_snapshot(config: &Path) -> Snapshot {
    // Read-only compatibility API. Writers use the checked variant below so a
    // corrupt or unreadable snapshot can never be silently replaced.
    read_global_snapshot_checked(config).unwrap_or_default()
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
                Ok(read_global_snapshot_checked(config)?.bangs)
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
    with_state_lock(config, || {
        if profile_dir == "Default" {
            // Keep the legacy global snapshot and the per-profile representation
            // in one locked RMW cycle, without disturbing policies or mode.
            let mut snapshot = load_checked(config)?;
            snapshot.bangs = bangs;
            snapshot.updated_at = now_secs();
            save_unlocked(config, &snapshot)
        } else {
            save_bangs(config, profile_dir, bangs)
        }
    })
}

/// Runs a bang snapshot read-modify-write cycle while holding both the
/// in-process mutex and the inter-process flock. Callers must not perform the
/// read separately: doing so would reintroduce a lost-update race.
pub fn update_bangs_with(
    config: &Path,
    profile_dir: &str,
    update: impl FnOnce(&mut Vec<SnapshotBang>),
) -> Result<(), String> {
    with_state_lock(config, || {
        let mut bangs = load_bangs(config, profile_dir)?;
        update(&mut bangs);
        if profile_dir == "Default" {
            let mut snapshot = load_checked(config)?;
            snapshot.bangs = bangs;
            snapshot.updated_at = now_secs();
            save_unlocked(config, &snapshot)
        } else {
            save_bangs(config, profile_dir, bangs)
        }
    })
}

fn load_checked(config: &Path) -> Result<Snapshot, String> {
    let mut snapshot = read_global_snapshot_checked(config)?;
    snapshot.bangs = load_bangs(config, "Default")?;
    Ok(snapshot)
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

fn save_unlocked(config: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let path = config.join(SNAPSHOT_FILE);
    let raw = serde_json::to_string_pretty(snapshot)
        .map_err(|error| format!("Could not encode the snapshot: {error}"))?;
    write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save the snapshot: {error}"))?;
    // Preserve the old `save` API for Default while keeping the new per-profile
    // representation authoritative for profile-aware operations.
    save_bangs(config, "Default", snapshot.bangs.clone())
}

pub fn save(config: &Path, snapshot: &Snapshot) -> Result<(), String> {
    with_state_lock(config, || save_unlocked(config, snapshot))
}

/// Compatibility wrapper: the old global bangs update belongs to `Default`.
pub fn update_bangs(config: &Path, bangs: Vec<SnapshotBang>) -> Result<(), String> {
    update_bangs_for_profile(config, "Default", bangs)
}

fn update_snapshot_with(
    config: &Path,
    update: impl FnOnce(&mut Snapshot),
) -> Result<(), String> {
    with_state_lock(config, || {
        let mut snapshot = load_checked(config)?;
        update(&mut snapshot);
        snapshot.updated_at = now_secs();
        save_unlocked(config, &snapshot)
    })
}

pub fn update_policies(config: &Path, policies: Vec<String>) -> Result<(), String> {
    update_snapshot_with(config, |snapshot| snapshot.policies = policies)
}

pub fn load_resource_mode(config: &Path) -> ResourceMode {
    load(config).resource_mode
}

pub fn load_resource_mode_checked(config: &Path) -> Result<ResourceMode, String> {
    Ok(load_checked(config)?.resource_mode)
}

pub fn save_resource_mode(config: &Path, mode: ResourceMode) -> Result<(), String> {
    update_snapshot_with(config, |snapshot| snapshot.resource_mode = mode)
}

fn read_sync_state_checked(config: &Path) -> Result<SyncState, String> {
    let path = config.join(SYNC_STATE_FILE);
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("Could not read sync state {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(SyncState::default()),
        Err(error) => Err(format!("Could not read sync state {}: {error}", path.display())),
    }
}

pub fn load_sync_state(config: &Path) -> SyncState {
    // Compatibility for read-only callers. The notification transaction uses
    // the checked variant so malformed state cannot cause a duplicate notice.
    read_sync_state_checked(config).unwrap_or_default()
}

fn write_sync_state_unlocked(config: &Path, state: &SyncState) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(state)
        .map_err(|error| format!("Could not encode the sync state: {error}"))?;
    write_atomic(&config.join(SYNC_STATE_FILE), raw.as_bytes())
        .map_err(|error| format!("Could not save the sync state: {error}"))
}

fn clear_sync_state_unlocked(config: &Path) -> Result<(), String> {
    let path = config.join(SYNC_STATE_FILE);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Could not remove the sync state: {error}")),
    }
}

// These two helpers are deliberately crate-visible only for a caller that
// already holds `with_state_lock`; using them without that guard would reopen
// the cross-process notification race.
pub(crate) fn load_sync_state_for_update(config: &Path) -> Result<SyncState, String> {
    read_sync_state_checked(config)
}

pub(crate) fn save_sync_state_unlocked(config: &Path, state: &SyncState) -> Result<(), String> {
    write_sync_state_unlocked(config, state)
}

pub(crate) fn clear_sync_state_unlocked_for_update(config: &Path) -> Result<(), String> {
    clear_sync_state_unlocked(config)
}

pub fn save_sync_state(config: &Path, state: &SyncState) -> Result<(), String> {
    with_state_lock(config, || write_sync_state_unlocked(config, state))
}

pub fn clear_sync_state(config: &Path) -> Result<(), String> {
    with_state_lock(config, || clear_sync_state_unlocked(config))
}

/// Atomically updates the sync bookkeeping under the same lock used by all
/// other state writers.
pub fn update_sync_state(
    config: &Path,
    update: impl FnOnce(&mut SyncState),
) -> Result<(), String> {
    with_state_lock(config, || {
        let mut state = read_sync_state_checked(config)?;
        update(&mut state);
        write_sync_state_unlocked(config, &state)
    })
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

    #[test]
    fn bang_read_modify_write_cycles_are_serialized() {
        let config = temp_config("locked-rmw");
        let mut workers = Vec::new();
        for index in 0..8 {
            let config = config.clone();
            workers.push(std::thread::spawn(move || {
                let keyword = format!("!key{index}");
                update_bangs_with(&config, "Default", |bangs| {
                    bangs.push(bang(&keyword));
                })
                .unwrap();
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }

        let snapshot = load(&config);
        assert_eq!(snapshot.bangs.len(), 8, "a locked update was lost");
        let mut keywords: Vec<&str> = snapshot
            .bangs
            .iter()
            .map(|entry| entry.keyword.as_str())
            .collect();
        keywords.sort_unstable();
        keywords.dedup();
        assert_eq!(keywords.len(), 8);
        let _ = fs::remove_dir_all(&config);
    }

    #[test]
    fn corrupt_snapshot_is_not_silently_replaced_during_an_update() {
        let config = temp_config("corrupt-update");
        let path = config.join(SNAPSHOT_FILE);
        fs::write(&path, b"not json").unwrap();
        assert!(update_policies(&config, vec!["lens".to_string()]).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"not json");
        let _ = fs::remove_dir_all(&config);
    }

    #[cfg(unix)]
    #[test]
    fn state_flock_excludes_a_second_file_description() {
        use std::os::fd::AsRawFd;

        let config = temp_config("flock");
        let guard = StateFileLock::acquire(&config).unwrap();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(config.join(STATE_LOCK_FILE))
            .unwrap();
        let blocked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_ne!(blocked, 0, "a second flock unexpectedly succeeded");
        drop(guard);
        let acquired = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_eq!(acquired, 0, "flock was not released");
        unsafe {
            libc::flock(file.as_raw_fd(), libc::LOCK_UN);
        }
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
