use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The Chrome profile Chromify should write to. Chrome keeps both the last
/// used profile and a per-profile display name in `Local State`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveProfile {
    pub dir: String,
    pub name: String,
}

impl ActiveProfile {
    pub fn path(&self, root: &Path) -> PathBuf {
        root.join(&self.dir)
    }
}

/// One entry of the profile picker. `dir` is the folder name Chrome uses on
/// disk (`Default`, `Profile 1`, …); `name` is the human display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInfo {
    pub dir: String,
    pub name: String,
    pub active: bool,
}

pub(crate) fn profile_dir_name(name: &str) -> bool {
    name == "Default"
        || name
            .strip_prefix("Profile ")
            .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

fn first_profile_dir(root: &Path) -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| profile_dir_name(name))
        .collect();
    names.sort();
    names.into_iter().next()
}

/// Picks the profile Chrome most recently used, falling back to `Default`.
/// `last_used` is checked first, then the tail of `last_active_profiles`.
fn candidate_dir(value: &Value) -> Option<String> {
    let profile = value.get("profile")?;
    if let Some(dir) = profile
        .get("last_used")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
    {
        return Some(dir.to_string());
    }

    profile
        .get("last_active_profiles")
        .and_then(Value::as_array)?
        .iter()
        .rev()
        .find_map(|entry| entry.as_str())
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
        .map(str::to_string)
}

fn display_name(value: &Value, dir: &str) -> Option<String> {
    value
        .get("profile")?
        .get("info_cache")?
        .get(dir)?
        .get("name")?
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

fn read_local_state(root: &Path) -> Option<Value> {
    fs::read_to_string(root.join("Local State"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
}

pub fn active_profile(root: &Path) -> ActiveProfile {
    let local_state = read_local_state(root);

    let candidate = local_state.as_ref().and_then(candidate_dir);
    let dir = candidate
        .filter(|dir| root.join(dir).is_dir())
        .or_else(|| {
            if root.join("Default").is_dir() {
                Some("Default".to_string())
            } else {
                first_profile_dir(root)
            }
        })
        .unwrap_or_else(|| "Default".to_string());

    let name = local_state
        .as_ref()
        .and_then(|value| display_name(value, &dir))
        .unwrap_or_else(|| dir.clone());

    ActiveProfile { dir, name }
}

/// Uses an explicitly selected profile when it exists, otherwise falls back to
/// the profile Chrome used last. The directory name is validated so a caller
/// can never escape the Chrome root.
pub fn select(root: &Path, dir: Option<&str>) -> ActiveProfile {
    let active = active_profile(root);
    let Some(dir) = dir.map(str::trim).filter(|dir| !dir.is_empty()) else {
        return active;
    };
    if !profile_dir_name(dir) || !root.join(dir).is_dir() {
        return active;
    }

    let name = read_local_state(root)
        .as_ref()
        .and_then(|value| display_name(value, dir))
        .unwrap_or_else(|| dir.to_string());
    ActiveProfile {
        dir: dir.to_string(),
        name,
    }
}

/// Lists every profile Chrome knows about in `Local State` (`info_cache`) plus
/// any on-disk profile folder, so the picker also works before Chrome writes
/// the cache. Sorted with `Default` first.
pub fn profiles(root: &Path) -> Vec<ProfileInfo> {
    let local_state = read_local_state(root);
    let active_dir = active_profile(root).dir;
    let mut entries: BTreeMap<String, String> = BTreeMap::new();

    if let Some(cache) = local_state
        .as_ref()
        .and_then(|value| value.get("profile"))
        .and_then(|profile| profile.get("info_cache"))
        .and_then(Value::as_object)
    {
        for dir in cache.keys() {
            if !profile_dir_name(dir) {
                continue;
            }
            let name = local_state
                .as_ref()
                .and_then(|value| display_name(value, dir))
                .unwrap_or_else(|| dir.clone());
            entries.insert(dir.clone(), name);
        }
    }

    if let Ok(read) = fs::read_dir(root) {
        for entry in read.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let dir = entry.file_name().to_string_lossy().into_owned();
            if profile_dir_name(&dir) && !entries.contains_key(&dir) {
                let name = local_state
                    .as_ref()
                    .and_then(|value| display_name(value, &dir))
                    .unwrap_or_else(|| dir.clone());
                entries.insert(dir, name);
            }
        }
    }

    let mut profiles: Vec<ProfileInfo> = entries
        .into_iter()
        .map(|(dir, name)| ProfileInfo {
            active: dir == active_dir,
            dir,
            name,
        })
        .collect();

    profiles.sort_by_key(|profile| {
        let rank = if profile.dir == "Default" {
            (0, 0)
        } else if let Some(number) = profile.dir.strip_prefix("Profile ") {
            (1, number.parse::<u32>().unwrap_or(u32::MAX))
        } else {
            (2, 0)
        };
        (rank, profile.dir.clone())
    });
    profiles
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

#[tauri::command]
pub fn profiles_list() -> Result<Vec<ProfileInfo>, String> {
    Ok(profiles(&chrome_root()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "chromify-profile-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Default")).unwrap();
        fs::create_dir_all(root.join("Profile 1")).unwrap();
        root
    }

    fn local_state(root: &Path, value: Value) {
        fs::write(root.join("Local State"), serde_json::to_string(&value).unwrap()).unwrap();
    }

    #[test]
    fn last_used_profile_wins_and_uses_its_display_name() {
        let root = fixture("last-used");
        local_state(
            &root,
            serde_json::json!({
                "profile": {
                    "last_used": "Profile 1",
                    "last_active_profiles": ["Default"],
                    "info_cache": {
                        "Default": { "name": "Mr.Пых" },
                        "Profile 1": { "name": "Работа" }
                    }
                }
            }),
        );

        let profile = active_profile(&root);
        assert_eq!(profile.dir, "Profile 1");
        assert_eq!(profile.name, "Работа");
        assert_eq!(profile.path(&root), root.join("Profile 1"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn last_active_profiles_is_the_fallback_when_last_used_is_missing() {
        let root = fixture("last-active");
        local_state(
            &root,
            serde_json::json!({
                "profile": {
                    "last_active_profiles": ["Default", "Profile 1"],
                    "info_cache": {
                        "Default": { "name": "Mr.Пых" },
                        "Profile 1": { "name": "Работа" }
                    }
                }
            }),
        );

        let profile = active_profile(&root);
        assert_eq!(profile.dir, "Profile 1");
        assert_eq!(profile.name, "Работа");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_local_state_or_unknown_profile_falls_back_to_default() {
        let root = fixture("fallback");
        let profile = active_profile(&root);
        assert_eq!(profile.dir, "Default");
        assert_eq!(profile.name, "Default");

        local_state(
            &root,
            serde_json::json!({
                "profile": {
                    "last_used": "Profile 9",
                    "info_cache": { "Default": { "name": "Mr.Пых" } }
                }
            }),
        );
        let profile = active_profile(&root);
        assert_eq!(profile.dir, "Default");
        assert_eq!(profile.name, "Mr.Пых");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn profiles_come_from_info_cache_with_display_names_and_active_flag() {
        let root = fixture("profiles");
        local_state(
            &root,
            serde_json::json!({
                "profile": {
                    "last_used": "Profile 1",
                    "info_cache": {
                        "Profile 1": { "name": "Работа" },
                        "Default": { "name": "Mr.Пых" }
                    }
                }
            }),
        );

        let list = profiles(&root);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].dir, "Default");
        assert_eq!(list[0].name, "Mr.Пых");
        assert!(!list[0].active);
        assert_eq!(list[1].dir, "Profile 1");
        assert_eq!(list[1].name, "Работа");
        assert!(list[1].active);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn profiles_include_folders_missing_from_info_cache() {
        let root = fixture("profiles-extra");
        fs::create_dir_all(root.join("Profile 2")).unwrap();
        local_state(
            &root,
            serde_json::json!({
                "profile": { "info_cache": { "Default": { "name": "Main" } } }
            }),
        );

        let list = profiles(&root);
        assert_eq!(
            list.iter().map(|profile| profile.dir.as_str()).collect::<Vec<_>>(),
            vec!["Default", "Profile 1", "Profile 2"]
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn select_uses_a_valid_folder_and_rejects_unknown_or_escaping_names() {
        let root = fixture("select");
        local_state(
            &root,
            serde_json::json!({
                "profile": {
                    "last_used": "Default",
                    "info_cache": {
                        "Default": { "name": "Mr.Пых" },
                        "Profile 1": { "name": "Работа" }
                    }
                }
            }),
        );

        let selected = select(&root, Some("Profile 1"));
        assert_eq!(selected.dir, "Profile 1");
        assert_eq!(selected.name, "Работа");

        assert_eq!(select(&root, Some("Profile 9")).dir, "Default");
        assert_eq!(select(&root, Some("../etc")).dir, "Default");
        assert_eq!(select(&root, None).dir, "Default");

        let _ = fs::remove_dir_all(&root);
    }
}
