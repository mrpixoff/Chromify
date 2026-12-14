use crate::profile::ActiveProfile;
use crate::{chrome, profile, state};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// The four site-permission types Chromify audits. Chrome stores them under
/// `profile.exceptions` in each profile's `Preferences` file.
struct PermissionKind {
    id: &'static str,
    chrome_key: &'static str,
}

const KINDS: &[PermissionKind] = &[
    PermissionKind {
        id: "notifications",
        chrome_key: "notifications",
    },
    PermissionKind {
        id: "geolocation",
        chrome_key: "geolocation",
    },
    PermissionKind {
        id: "microphone",
        chrome_key: "media_stream_mic",
    },
    PermissionKind {
        id: "camera",
        chrome_key: "media_stream_camera",
    },
];

const BACKUP_FILE: &str = "Preferences.bak";
const ALLOW: i64 = 1;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PermissionEntry {
    /// Chromify permission id: notifications, geolocation, microphone, camera.
    pub permission: String,
    /// Display domain derived from Chrome's exception pattern.
    pub domain: String,
    /// The exact key Chrome uses, needed to revoke one site.
    pub pattern: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsStatus {
    pub permissions: Vec<PermissionEntry>,
    pub chrome_running: bool,
    pub profile_name: String,
    pub backup_available: bool,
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

fn preferences_path(root: &Path, selected: &ActiveProfile) -> PathBuf {
    selected.path(root).join("Preferences")
}

fn config_dir() -> Result<PathBuf, String> {
    state::config_dir()
}

fn chrome_running() -> bool {
    std::env::var_os("CHROMIFY_CHROME_ROOT").is_none() && chrome::is_running()
}

fn load_preferences(path: &Path) -> Result<Value, String> {
    let raw = fs::read_to_string(path)
        .map_err(|error| format!("Could not read Chrome's Preferences: {error}"))?;
    serde_json::from_str(&raw)
        .map_err(|error| format!("Chrome's Preferences file is not valid JSON: {error}"))
}

fn save_preferences(path: &Path, value: &Value) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(value)
        .map_err(|error| format!("Could not encode Chrome's Preferences: {error}"))?;
    fs::write(path, raw).map_err(|error| format!("Could not save Chrome's Preferences: {error}"))
}

fn domain_of(pattern: &str) -> String {
    let authority = pattern.split(',').next().unwrap_or(pattern);
    let host = authority.split("://").nth(1).unwrap_or(authority);
    let host = host.trim_start_matches("[*.]").trim_start_matches("*.");
    let host = host.split(&[':', '/'][..]).next().unwrap_or(host);
    let domain = host.trim().trim_end_matches('.').to_lowercase();
    if domain.is_empty() {
        pattern.to_string()
    } else {
        domain
    }
}

fn allowed_permissions(value: &Value) -> Vec<PermissionEntry> {
    let Some(exceptions) = value
        .get("profile")
        .and_then(|profile| profile.get("exceptions"))
    else {
        return Vec::new();
    };

    let mut permissions = Vec::new();
    for kind in KINDS {
        let Some(map) = exceptions.get(kind.chrome_key).and_then(Value::as_object) else {
            continue;
        };
        for (pattern, entry) in map {
            let setting = entry.get("setting").and_then(Value::as_i64).unwrap_or(0);
            if setting != ALLOW {
                continue;
            }
            permissions.push(PermissionEntry {
                permission: kind.id.to_string(),
                domain: domain_of(pattern),
                pattern: pattern.clone(),
            });
        }
    }

    permissions.sort_by(|a, b| {
        a.domain
            .cmp(&b.domain)
            .then_with(|| a.permission.cmp(&b.permission))
    });
    permissions
}

fn ensure_backup(preferences: &Path, config: &Path) -> Result<PathBuf, String> {
    let backup = config.join(BACKUP_FILE);
    if backup.is_file() {
        return Ok(backup);
    }
    if !preferences.is_file() {
        return Err("Chrome's Preferences file was not found.".to_string());
    }
    fs::copy(preferences, &backup)
        .map_err(|error| format!("Could not back up Chrome's Preferences: {error}"))?;
    Ok(backup)
}

fn revoke_at(preferences: &Path, permission: &str, pattern: &str) -> Result<bool, String> {
    let kind = KINDS
        .iter()
        .find(|kind| kind.id == permission)
        .ok_or_else(|| format!("Unknown permission type: {permission}"))?;

    let mut value = load_preferences(preferences)?;
    let exceptions = value
        .get_mut("profile")
        .and_then(|profile| profile.get_mut("exceptions"))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "Chrome has no site exceptions to revoke.".to_string())?;

    let removed = exceptions
        .get_mut(kind.chrome_key)
        .and_then(Value::as_object_mut)
        .and_then(|map| map.remove(pattern))
        .is_some();

    if removed {
        let now_empty = exceptions
            .get(kind.chrome_key)
            .and_then(Value::as_object)
            .is_some_and(|map| map.is_empty());
        if now_empty {
            exceptions.remove(kind.chrome_key);
        }
        save_preferences(preferences, &value)?;
    }
    Ok(removed)
}

/// Removes every stored allow exception for the four audited permission types,
/// which puts Chrome back to its default “ask” behaviour for sites. Explicit
/// blocks are kept: they are not granted permissions.
fn reset_at(preferences: &Path) -> Result<usize, String> {
    let mut value = load_preferences(preferences)?;
    let Some(exceptions) = value
        .get_mut("profile")
        .and_then(|profile| profile.get_mut("exceptions"))
        .and_then(Value::as_object_mut)
    else {
        return Ok(0);
    };

    let mut removed = 0;
    let mut empty = Vec::new();
    for kind in KINDS {
        let Some(map) = exceptions
            .get_mut(kind.chrome_key)
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        let before = map.len();
        map.retain(|_, entry| {
            entry.get("setting").and_then(Value::as_i64) != Some(ALLOW)
        });
        removed += before - map.len();
        if map.is_empty() {
            empty.push(kind.chrome_key);
        }
    }
    for key in empty {
        exceptions.remove(key);
    }
    save_preferences(preferences, &value)?;
    Ok(removed)
}

fn status_at(root: &Path, selected: &ActiveProfile) -> PermissionsStatus {
    let preferences = preferences_path(root, selected);
    let permissions = fs::read_to_string(&preferences)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .map(|value| allowed_permissions(&value))
        .unwrap_or_default();
    PermissionsStatus {
        permissions,
        chrome_running: chrome_running(),
        profile_name: selected.name.clone(),
        backup_available: config_dir()
            .map(|dir| dir.join(BACKUP_FILE).is_file())
            .unwrap_or(false),
    }
}

fn require_closed() -> Result<(), String> {
    if chrome_running() {
        return Err("Chrome is running. Quit it before changing site permissions.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn permissions_status(profile_dir: Option<String>) -> Result<PermissionsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select(&root, profile_dir.as_deref());
    Ok(status_at(&root, &selected))
}

#[tauri::command]
pub fn permissions_revoke(
    permission: String,
    pattern: String,
    profile_dir: Option<String>,
) -> Result<PermissionsStatus, String> {
    require_closed()?;
    let root = chrome_root()?;
    let selected = profile::select(&root, profile_dir.as_deref());
    let preferences = preferences_path(&root, &selected);
    ensure_backup(&preferences, &config_dir()?)?;
    revoke_at(&preferences, &permission, &pattern)?;
    Ok(status_at(&root, &selected))
}

#[tauri::command]
pub fn permissions_reset(profile_dir: Option<String>) -> Result<PermissionsStatus, String> {
    require_closed()?;
    let root = chrome_root()?;
    let selected = profile::select(&root, profile_dir.as_deref());
    let preferences = preferences_path(&root, &selected);
    ensure_backup(&preferences, &config_dir()?)?;
    reset_at(&preferences)?;
    Ok(status_at(&root, &selected))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "chromify-permissions-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("chrome");
        let config = base.join("config");
        fs::create_dir_all(root.join("Default")).unwrap();
        fs::create_dir_all(&config).unwrap();
        (root, config)
    }

    fn write_preferences(path: &Path) {
        let value = serde_json::json!({
            "profile": {
                "exceptions": {
                    "notifications": {
                        "https://b.example:443,*": { "setting": 1 },
                        "https://blocked.example:443,*": { "setting": 2 }
                    },
                    "geolocation": {
                        "https://a.example:443,*": { "setting": 1 }
                    },
                    "media_stream_mic": {
                        "https://b.example:443,*": { "setting": 1 }
                    },
                    "media_stream_camera": {
                        "[*.]camera.example,*": { "setting": 1 }
                    },
                    "autoplay": {
                        "https://b.example:443,*": { "setting": 1 }
                    }
                }
            }
        });
        fs::write(path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
    }

    fn prefs(root: &Path) -> PathBuf {
        root.join("Default").join("Preferences")
    }

    #[test]
    fn parses_only_allowed_sites_sorted_by_domain() {
        let (root, _) = fixture("parse");
        let path = prefs(&root);
        write_preferences(&path);
        let value = load_preferences(&path).unwrap();

        let entries = allowed_permissions(&value);
        let summary: Vec<(&str, &str)> = entries
            .iter()
            .map(|entry| (entry.domain.as_str(), entry.permission.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("a.example", "geolocation"),
                ("b.example", "microphone"),
                ("b.example", "notifications"),
                ("camera.example", "camera"),
            ]
        );
        // A denied notification site and unrelated permission types are hidden.
        assert!(!entries.iter().any(|entry| entry.domain == "blocked.example"));
        assert!(!entries.iter().any(|entry| entry.permission == "autoplay"));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn revoking_one_site_removes_only_that_pattern() {
        let (root, _) = fixture("revoke");
        let path = prefs(&root);
        write_preferences(&path);

        assert!(revoke_at(&path, "notifications", "https://b.example:443,*").unwrap());
        let value = load_preferences(&path).unwrap();
        let entries = allowed_permissions(&value);
        assert!(!entries.iter().any(|entry| {
            entry.permission == "notifications" && entry.domain == "b.example"
        }));
        // The same site keeps its microphone grant.
        assert!(entries
            .iter()
            .any(|entry| entry.permission == "microphone" && entry.domain == "b.example"));
        // Revoking a missing pattern is a no-op.
        assert!(!revoke_at(&path, "notifications", "https://nope.example,*").unwrap());
        assert!(revoke_at(&path, "nope", "https://b.example,*").is_err());

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn reset_clears_all_grants_but_leaves_other_exceptions() {
        let (root, _) = fixture("reset");
        let path = prefs(&root);
        write_preferences(&path);

        assert_eq!(reset_at(&path).unwrap(), 4);
        let value = load_preferences(&path).unwrap();
        assert!(allowed_permissions(&value).is_empty());
        let exceptions = value
            .get("profile")
            .and_then(|profile| profile.get("exceptions"))
            .and_then(Value::as_object)
            .unwrap();
        assert!(exceptions.contains_key("autoplay"));
        assert!(exceptions.contains_key("notifications"));
        let notifications = exceptions["notifications"].as_object().unwrap();
        assert_eq!(notifications.len(), 1, "an explicit block is not a grant");
        assert_eq!(
            notifications["https://blocked.example:443,*"]["setting"].as_i64(),
            Some(2)
        );
        assert!(!exceptions.contains_key("media_stream_camera"));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn backup_is_created_once_and_keeps_the_original_file() {
        let (root, config) = fixture("backup");
        let path = prefs(&root);
        write_preferences(&path);
        let original = fs::read(&path).unwrap();

        let backup = ensure_backup(&path, &config).unwrap();
        assert_eq!(backup, config.join(BACKUP_FILE));
        assert_eq!(fs::read(&backup).unwrap(), original);

        // A later change must not overwrite the first backup.
        revoke_at(&path, "notifications", "https://b.example:443,*").unwrap();
        ensure_backup(&path, &config).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn domain_extraction_handles_ports_wildcards_and_plain_patterns() {
        assert_eq!(domain_of("https://Example.COM:443,*"), "example.com");
        assert_eq!(domain_of("[*.]sub.example.com,*"), "sub.example.com");
        assert_eq!(domain_of("https://a.example/path,*"), "a.example");
        assert_eq!(domain_of("weird-pattern"), "weird-pattern");
    }

    #[test]
    fn status_shape_is_stable_for_the_frontend() {
        let status = PermissionsStatus {
            permissions: vec![PermissionEntry {
                permission: "notifications".to_string(),
                domain: "example.com".to_string(),
                pattern: "https://example.com:443,*".to_string(),
            }],
            chrome_running: false,
            profile_name: "Default".to_string(),
            backup_available: true,
        };
        let json = serde_json::to_value(status).unwrap();
        assert_eq!(json["permissions"][0]["permission"], "notifications");
        assert_eq!(json["permissions"][0]["domain"], "example.com");
        assert_eq!(json["permissions"][0]["pattern"], "https://example.com:443,*");
        assert_eq!(json["chromeRunning"], false);
        assert_eq!(json["backupAvailable"], true);
    }
}
