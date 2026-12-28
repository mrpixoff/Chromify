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
    /// Resolves this profile without following a symlink at the profile
    /// directory itself. Callers must propagate the error instead of falling
    /// back to a lexical path when resolution fails.
    pub fn path(&self, root: &Path) -> Result<PathBuf, String> {
        resolve_profile_dir(root, &self.dir)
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

/// Resolves a Chrome profile directory and rejects traversal and symlinks.
///
/// The returned path is canonical. In particular, checking only `is_dir()` is
/// not sufficient: it follows a symlink and would allow a profile named
/// `Default` to point outside the Chrome root.
pub fn resolve_profile_dir(root: &Path, dir: &str) -> Result<PathBuf, String> {
    if !profile_dir_name(dir) {
        return Err(format!(
            "Invalid Chrome profile folder name: {dir:?}; expected Default or Profile <digits>"
        ));
    }

    let canonical_root = root.canonicalize().map_err(|error| {
        format!("Could not resolve Chrome root {}: {error}", root.display())
    })?;
    if !canonical_root.is_dir() {
        return Err(format!("Chrome root is not a directory: {}", root.display()));
    }

    let candidate = root.join(dir);
    let metadata = fs::symlink_metadata(&candidate).map_err(|error| {
        format!("Could not inspect Chrome profile {}: {error}", candidate.display())
    })?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "Refusing to use symlinked Chrome profile: {}",
            candidate.display()
        ));
    }
    if !metadata.is_dir() {
        return Err(format!(
            "Chrome profile is not a directory: {}",
            candidate.display()
        ));
    }

    let canonical_profile = candidate.canonicalize().map_err(|error| {
        format!("Could not resolve Chrome profile {}: {error}", candidate.display())
    })?;
    if canonical_profile == canonical_root
        || !canonical_profile.starts_with(&canonical_root)
        || canonical_profile.parent() != Some(canonical_root.as_path())
    {
        return Err(format!(
            "Chrome profile escapes the Chrome root: {}",
            candidate.display()
        ));
    }
    Ok(canonical_profile)
}

/// Resolves a relative path below an already validated profile directory.
/// Existing symlink components are rejected, and an existing final target is
/// canonicalized and checked against the canonical profile root. Missing
/// targets are allowed so callers can produce their normal "not found" error
/// or create a new file in a safe location.
pub(crate) fn resolve_relative_path(
    profile_dir: &Path,
    relative: &str,
) -> Result<PathBuf, String> {
    if relative.is_empty() {
        return Err("Profile-relative path must not be empty".to_string());
    }
    let relative_path = Path::new(relative);
    let mut parts = Vec::new();
    for component in relative_path.components() {
        match component {
            std::path::Component::Normal(part) => parts.push(part.to_os_string()),
            _ => {
                return Err(format!(
                    "Unsafe profile-relative path: {relative:?}"
                ))
            }
        }
    }
    if parts.is_empty() {
        return Err(format!("Unsafe profile-relative path: {relative:?}"));
    }

    let canonical_profile = profile_dir.canonicalize().map_err(|error| {
        format!(
            "Could not resolve Chrome profile {}: {error}",
            profile_dir.display()
        )
    })?;
    let mut current = canonical_profile.clone();
    let mut missing = false;
    for (index, part) in parts.iter().enumerate() {
        current.push(part);
        if missing {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(format!(
                        "Refusing to follow symlink in Chrome profile: {}",
                        current.display()
                    ));
                }
                if index + 1 < parts.len() && !metadata.is_dir() {
                    return Err(format!(
                        "Non-directory component in Chrome profile path: {}",
                        current.display()
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                missing = true;
            }
            Err(error) => {
                return Err(format!(
                    "Could not inspect Chrome profile path {}: {error}",
                    current.display()
                ))
            }
        }
    }

    if missing {
        // All existing components were checked above and all remaining
        // components are normal names. The path therefore stays below the
        // canonical profile directory even when the final target is absent.
        return Ok(current);
    }

    let canonical = current.canonicalize().map_err(|error| {
        format!("Could not resolve Chrome profile path {}: {error}", current.display())
    })?;
    if canonical == canonical_profile || !canonical.starts_with(&canonical_profile) {
        return Err(format!(
            "Chrome profile path escapes its root: {}",
            current.display()
        ));
    }
    Ok(canonical)
}

fn safe_profile_dirs(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| profile_dir_name(name))
        .filter(|name| resolve_profile_dir(root, name).is_ok())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn candidate_dirs(value: Option<&Value>) -> Vec<String> {
    let Some(profile) = value.and_then(|value| value.get("profile")) else {
        return Vec::new();
    };
    let mut candidates = Vec::new();
    if let Some(dir) = profile
        .get("last_used")
        .and_then(Value::as_str)
        .filter(|dir| !dir.is_empty())
    {
        candidates.push(dir.to_string());
    }
    if let Some(active) = profile.get("last_active_profiles").and_then(Value::as_array) {
        candidates.extend(
            active
                .iter()
                .rev()
                .filter_map(Value::as_str)
                .filter(|dir| !dir.is_empty())
                .map(str::to_string),
        );
    }
    candidates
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

fn profile_with_display_name(
    local_state: Option<&Value>,
    dir: &str,
) -> ActiveProfile {
    let name = local_state
        .and_then(|value| display_name(value, dir))
        .unwrap_or_else(|| dir.to_string());
    ActiveProfile {
        dir: dir.to_string(),
        name,
    }
}

/// Checked active-profile selection used by operations which can write or
/// delete files. Invalid or unsafe existing Local State candidates are errors;
/// stale names for missing profiles may fall back to another safe profile.
pub fn try_active_profile(root: &Path) -> Result<ActiveProfile, String> {
    let local_state = read_local_state(root);
    let mut candidates = candidate_dirs(local_state.as_ref());
    candidates.extend(safe_profile_dirs(root));

    let mut seen = Vec::new();
    for dir in candidates {
        if seen.contains(&dir) {
            continue;
        }
        seen.push(dir.clone());
        if !profile_dir_name(&dir) {
            return Err(format!(
                "Invalid Chrome profile folder name in Local State: {dir:?}; expected Default or Profile <digits>"
            ));
        }

        // A missing, valid profile name is harmless: Chrome can leave a stale
        // last-used name behind, so continue to the next candidate. An
        // existing but unsafe candidate is different: fail closed instead of
        // silently operating on another profile.
        match fs::symlink_metadata(root.join(&dir)) {
            Ok(_) => {
                resolve_profile_dir(root, &dir)?;
                return Ok(profile_with_display_name(local_state.as_ref(), &dir));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(format!(
                    "Could not inspect Chrome profile {}: {error}",
                    root.join(&dir).display()
                ));
            }
        }
    }
    Err("No safe Chrome profile directory was found".to_string())
}

/// Checked selection for commands. An explicitly supplied unsafe name is an
/// error; with no explicit name, active-profile fallback is used.
pub fn select_checked(root: &Path, dir: Option<&str>) -> Result<ActiveProfile, String> {
    let Some(dir) = dir.map(str::trim).filter(|dir| !dir.is_empty()) else {
        return try_active_profile(root);
    };
    resolve_profile_dir(root, dir)?;
    let local_state = read_local_state(root);
    Ok(profile_with_display_name(local_state.as_ref(), dir))
}

/// Lists every profile Chrome knows about in `Local State` (`info_cache`) plus
/// any on-disk profile folder, so the picker also works before Chrome writes
/// the cache. Sorted with `Default` first.
pub fn profiles(root: &Path) -> Vec<ProfileInfo> {
    let local_state = read_local_state(root);
    let active_dir = try_active_profile(root)
        .map(|profile| profile.dir)
        .unwrap_or_default();
    let mut entries: BTreeMap<String, String> = BTreeMap::new();

    if let Some(cache) = local_state
        .as_ref()
        .and_then(|value| value.get("profile"))
        .and_then(|profile| profile.get("info_cache"))
        .and_then(Value::as_object)
    {
        for dir in cache.keys() {
            if !profile_dir_name(dir) || resolve_profile_dir(root, dir).is_err() {
                continue;
            }
            let name = local_state
                .as_ref()
                .and_then(|value| display_name(value, dir))
                .unwrap_or_else(|| dir.clone());
            entries.insert(dir.clone(), name);
        }
    }

    for dir in safe_profile_dirs(root) {
        if !entries.contains_key(&dir) {
            let name = local_state
                .as_ref()
                .and_then(|value| display_name(value, &dir))
                .unwrap_or_else(|| dir.clone());
            entries.insert(dir, name);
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

        let profile = try_active_profile(&root).unwrap();
        assert_eq!(profile.dir, "Profile 1");
        assert_eq!(profile.name, "Работа");
        assert_eq!(
            profile.path(&root).unwrap(),
            root.join("Profile 1").canonicalize().unwrap()
        );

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

        let profile = try_active_profile(&root).unwrap();
        assert_eq!(profile.dir, "Profile 1");
        assert_eq!(profile.name, "Работа");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_local_state_or_unknown_profile_falls_back_to_default() {
        let root = fixture("fallback");
        let profile = try_active_profile(&root).unwrap();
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
        let profile = try_active_profile(&root).unwrap();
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

        let selected = select_checked(&root, Some("Profile 1")).unwrap();
        assert_eq!(selected.dir, "Profile 1");
        assert_eq!(selected.name, "Работа");

        assert!(select_checked(&root, Some("Profile 9")).is_err());
        assert!(select_checked(&root, Some("../etc")).is_err());
        assert!(select_checked(&root, Some("/tmp")).is_err());
        assert_eq!(select_checked(&root, None).unwrap().dir, "Default");

        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod stage1_regression_tests {
    use super::*;

    fn base(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "chromify-stage1-profile-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("Chrome/Profile 1")).unwrap();
        fs::create_dir_all(path.join("outside")).unwrap();
        path
    }

    #[test]
    fn resolver_rejects_traversal_absolute_and_arbitrary_names() {
        let base = base("names");
        let root = base.join("Chrome");
        for name in ["../outside", "/tmp", "Profile x", "Profile 1/../Default", "other"] {
            assert!(resolve_profile_dir(&root, name).is_err(), "accepted {name:?}");
            assert!(select_checked(&root, Some(name)).is_err(), "selected {name:?}");
        }
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn unsafe_local_state_candidate_fails_closed() {
        let base = base("local-state");
        let root = base.join("Chrome");
        fs::write(
            root.join("Local State"),
            serde_json::json!({"profile": {"last_used": "../outside"}}).to_string(),
        )
        .unwrap();
        assert!(try_active_profile(&root).is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn profile_and_relative_path_symlinks_are_rejected() {
        use std::os::unix::fs::symlink;

        let base = base("symlinks");
        let root = base.join("Chrome");
        let outside = base.join("outside");
        fs::write(outside.join("Web Data"), b"outside").unwrap();
        symlink(&outside, root.join("Default")).unwrap();
        assert!(resolve_profile_dir(&root, "Default").is_err());

        fs::write(
            root.join("Local State"),
            serde_json::json!({"profile": {"last_used": "Default"}}).to_string(),
        )
        .unwrap();
        assert!(try_active_profile(&root).is_err());

        let profile = root.join("Profile 1");
        symlink(outside.join("Web Data"), profile.join("Web Data")).unwrap();
        assert!(resolve_relative_path(&profile, "Web Data").is_err());
        assert_eq!(fs::read(outside.join("Web Data")).unwrap(), b"outside");
        let _ = fs::remove_dir_all(base);
    }
}
