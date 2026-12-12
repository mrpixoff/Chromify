use serde_json::Value;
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

fn profile_dir_name(name: &str) -> bool {
    name == "Default" || name.starts_with("Profile ")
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

pub fn active_profile(root: &Path) -> ActiveProfile {
    let local_state = fs::read_to_string(root.join("Local State"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());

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
}
