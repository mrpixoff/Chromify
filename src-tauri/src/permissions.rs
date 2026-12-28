use crate::profile::ActiveProfile;
use crate::{backup, chrome, profile, state};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// The four site-permission types Chromify audits. Modern Chrome stores them
/// under `profile.content_settings.exceptions` in each profile's `Preferences`
/// file; older builds used `profile.exceptions`, which is still read as a
/// fallback.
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

fn preferences_path(
    root: &Path,
    selected: &ActiveProfile,
) -> Result<PathBuf, String> {
    let profile_dir = selected.path(root)?;
    profile::resolve_relative_path(&profile_dir, "Preferences")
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
    state::write_atomic(path, raw.as_bytes())
        .map_err(|error| format!("Could not save Chrome's Preferences: {error}"))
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

/// The map Chrome uses for one exception type. Prefers the modern
/// `profile.content_settings.exceptions` container and falls back to the
/// legacy `profile.exceptions` one only when the modern map has no such key.
fn exception_map<'a>(value: &'a Value, chrome_key: &str) -> Option<&'a Value> {
    let modern = value
        .pointer("/profile/content_settings/exceptions")
        .and_then(|exceptions| exceptions.get(chrome_key))
        .filter(|map| map.is_object());
    modern.or_else(|| {
        value
            .pointer("/profile/exceptions")
            .and_then(|exceptions| exceptions.get(chrome_key))
            .filter(|map| map.is_object())
    })
}

fn allowed_permissions(value: &Value) -> Vec<PermissionEntry> {
    let mut permissions = Vec::new();
    for kind in KINDS {
        let Some(map) = exception_map(value, kind.chrome_key).and_then(Value::as_object) else {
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

fn ensure_backup(
    preferences: &Path,
    config: &Path,
    selected: &ActiveProfile,
) -> Result<PathBuf, String> {
    backup::ensure_preferences_backup(config, selected, preferences)
}

fn exceptions_object_mut(
    value: &mut Value,
    modern: bool,
) -> Option<&mut serde_json::Map<String, Value>> {
    if modern {
        value
            .pointer_mut("/profile/content_settings/exceptions")
            .and_then(Value::as_object_mut)
    } else {
        value
            .pointer_mut("/profile/exceptions")
            .and_then(Value::as_object_mut)
    }
}

fn revoke_in(value: &mut Value, modern: bool, chrome_key: &str, pattern: &str) -> bool {
    let Some(exceptions) = exceptions_object_mut(value, modern) else {
        return false;
    };
    let Some(map) = exceptions
        .get_mut(chrome_key)
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    let removed = map.remove(pattern).is_some();
    if removed
        && exceptions
            .get(chrome_key)
            .and_then(Value::as_object)
            .is_some_and(|map| map.is_empty())
    {
        exceptions.remove(chrome_key);
    }
    removed
}

fn revoke_at(preferences: &Path, permission: &str, pattern: &str) -> Result<bool, String> {
    let kind = KINDS
        .iter()
        .find(|kind| kind.id == permission)
        .ok_or_else(|| format!("Unknown permission type: {permission}"))?;

    let mut value = load_preferences(preferences)?;
    // Modern path first, legacy second.
    for modern in [true, false] {
        if revoke_in(&mut value, modern, kind.chrome_key, pattern) {
            save_preferences(preferences, &value)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Removes one container's stored allow exceptions for the audited types.
/// Explicit blocks (`setting: 2`), other permission types and all unrelated
/// settings in `Preferences` are left untouched.
fn reset_container(value: &mut Value, modern: bool) -> usize {
    let Some(exceptions) = exceptions_object_mut(value, modern) else {
        return 0;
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
    removed
}

/// Removes every stored allow exception for the four audited permission types,
/// which puts Chrome back to its default “ask” behaviour for sites. Explicit
/// blocks are kept: they are not granted permissions.
fn reset_at(preferences: &Path) -> Result<usize, String> {
    let mut value = load_preferences(preferences)?;
    let removed = reset_container(&mut value, true) + reset_container(&mut value, false);
    if removed > 0 {
        save_preferences(preferences, &value)?;
    }
    Ok(removed)
}

fn status_at(root: &Path, selected: &ActiveProfile) -> Result<PermissionsStatus, String> {
    let preferences = preferences_path(root, selected)?;
    let permissions = fs::read_to_string(&preferences)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .map(|value| allowed_permissions(&value))
        .unwrap_or_default();
    Ok(PermissionsStatus {
        permissions,
        chrome_running: chrome_running(),
        profile_name: selected.name.clone(),
        backup_available: config_dir()
            .map(|dir| backup::preferences_available(&dir, selected))
            .unwrap_or(false),
    })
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
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    status_at(&root, &selected)
}

#[tauri::command]
pub fn permissions_revoke(
    permission: String,
    pattern: String,
    profile_dir: Option<String>,
) -> Result<PermissionsStatus, String> {
    require_closed()?;
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    let preferences = preferences_path(&root, &selected)?;
    ensure_backup(&preferences, &config_dir()?, &selected)?;
    revoke_at(&preferences, &permission, &pattern)?;
    status_at(&root, &selected)
}

#[tauri::command]
pub fn permissions_reset(profile_dir: Option<String>) -> Result<PermissionsStatus, String> {
    require_closed()?;
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    let preferences = preferences_path(&root, &selected)?;
    ensure_backup(&preferences, &config_dir()?, &selected)?;
    reset_at(&preferences)?;
    status_at(&root, &selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODERN_FIXTURE: &str = include_str!("../tests/fixtures/chrome-preferences-modern.json");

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

    fn selected(name: &str) -> ActiveProfile {
        ActiveProfile {
            dir: "Default".to_string(),
            name: name.to_string(),
        }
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
    fn modern_chrome_content_settings_fixture_is_read_and_blocked_sites_are_ignored() {
        let (root, _) = fixture("modern-fixture");
        let path = prefs(&root);
        fs::write(&path, MODERN_FIXTURE).unwrap();
        let value = load_preferences(&path).unwrap();

        let entries = allowed_permissions(&value);
        let summary: Vec<(&str, &str)> = entries
            .iter()
            .map(|entry| (entry.domain.as_str(), entry.permission.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("maps.example", "geolocation"),
                ("meet.example", "camera"),
                ("meet.example", "microphone"),
                ("news.example", "notifications"),
            ]
        );

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn modern_path_revoke_and_reset_preserve_other_settings_and_explicit_blocks() {
        let (root, _) = fixture("modern-reset");
        let path = prefs(&root);
        fs::write(&path, MODERN_FIXTURE).unwrap();

        // Revoking one modern grant removes only that pattern.
        assert!(revoke_at(&path, "notifications", "https://news.example:443,*").unwrap());
        let value = load_preferences(&path).unwrap();
        assert!(!allowed_permissions(&value)
            .iter()
            .any(|entry| entry.domain == "news.example"));
        let exceptions = value
            .pointer("/profile/content_settings/exceptions")
            .and_then(Value::as_object)
            .unwrap();
        assert_eq!(
            exceptions["notifications"]["https://blocked.example:443,*"]["setting"].as_i64(),
            Some(2)
        );
        assert!(exceptions.contains_key("media_stream_mic"));
        assert!(value.pointer("/profile/exceptions").is_none());

        // Reset removes the remaining three grants (the revoked one is gone).
        assert_eq!(reset_at(&path).unwrap(), 3);
        let after = load_preferences(&path).unwrap();
        assert!(allowed_permissions(&after).is_empty());

        let exceptions = after
            .pointer("/profile/content_settings/exceptions")
            .and_then(Value::as_object)
            .unwrap();
        // Explicitly blocked site survives with setting 2.
        assert_eq!(
            exceptions["notifications"]["https://blocked.example:443,*"]["setting"].as_i64(),
            Some(2)
        );
        // Unrelated permission type survives.
        assert!(exceptions.contains_key("autoplay"));
        assert!(!exceptions.contains_key("geolocation"));
        assert!(!exceptions.contains_key("media_stream_mic"));
        assert!(!exceptions.contains_key("media_stream_camera"));

        // Unrelated preferences in the same file are untouched.
        assert_eq!(after["profile"]["content_settings"]["pref_version"], 1);
        assert_eq!(after["profile"]["exit_type"], "Normal");
        assert_eq!(after["profile"]["exited_cleanly"], true);
        assert_eq!(after["browser"]["has_seen_welcome_page"], true);
        assert_eq!(after["session"]["restore_on_startup"], 1);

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
    fn backup_is_created_once_per_profile_and_keeps_the_original_file() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = fixture("backup");
        let path = prefs(&root);
        write_preferences(&path);
        let original = fs::read(&path).unwrap();
        let profile = selected("Main");

        let backup = ensure_backup(&path, &config, &profile).unwrap();
        assert_eq!(
            backup,
            config.join("backups/Default/Preferences.bak")
        );
        assert_eq!(fs::read(&backup).unwrap(), original);
        let meta = config.join("backups/Default/backup.json");
        assert!(meta.is_file());
        let meta_raw = fs::read_to_string(meta).unwrap();
        assert!(meta_raw.contains("\"profileName\": \"Main\""));
        assert!(meta_raw.contains("\"createdAt\""));

        // A later change must not overwrite the first backup.
        revoke_at(&path, "notifications", "https://b.example:443,*").unwrap();
        ensure_backup(&path, &config, &profile).unwrap();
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
