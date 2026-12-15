use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SNAPSHOT_FILE: &str = "profile-state.json";
const SYNC_STATE_FILE: &str = "sync-check-state.json";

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

pub fn load(config: &Path) -> Snapshot {
    fs::read_to_string(config.join(SNAPSHOT_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save(config: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let path = config.join(SNAPSHOT_FILE);
    let raw = serde_json::to_string_pretty(snapshot)
        .map_err(|error| format!("Could not encode the snapshot: {error}"))?;
    fs::write(path, raw).map_err(|error| format!("Could not save the snapshot: {error}"))
}

pub fn update_bangs(config: &Path, bangs: Vec<SnapshotBang>) -> Result<(), String> {
    let mut snapshot = load(config);
    snapshot.bangs = bangs;
    snapshot.updated_at = now_secs();
    save(config, &snapshot)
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
    fs::write(config.join(SYNC_STATE_FILE), raw)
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
}
