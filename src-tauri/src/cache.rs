use crate::profile;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Categories the cleaner is allowed to touch. Each path is relative to a
/// Chrome profile folder. Passwords, cookies, history, bookmarks and
/// extensions are never listed here.
const CATEGORIES: &[(&str, &[&str])] = &[
    (
        "cache",
        &["Cache", "Code Cache", "GPUCache"],
    ),
    (
        "serviceWorker",
        &["Service Worker/CacheStorage", "Service Worker/ScriptCache"],
    ),
];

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

#[cfg(test)]
fn profile_dirs(root: &Path) -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(path) = profile::resolve_profile_dir(root, &name) {
                profiles.push(path);
            }
        }
    }
    profiles.sort();
    profiles
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    for entry in entries.flatten() {
        let entry_path = entry.path();
        match fs::symlink_metadata(&entry_path) {
            Ok(meta) if meta.file_type().is_symlink() => {}
            Ok(meta) if meta.is_dir() => total += dir_size(&entry_path),
            Ok(meta) if meta.is_file() => total += meta.len(),
            _ => {}
        }
    }
    total
}

fn category_bytes(profiles: &[PathBuf], subpaths: &[&str]) -> u64 {
    let mut total = 0;
    for profile_dir in profiles {
        for subpath in subpaths {
            let Ok(target) = profile::resolve_relative_path(profile_dir, subpath) else {
                continue;
            };
            if target.is_dir() {
                total += dir_size(&target);
            }
        }
    }
    total
}

/// `root` is the Chrome data folder. Kept as a parameter so the cleaner can be
/// unit-tested against a temporary directory.
#[cfg(test)]
fn scan_root(root: &Path) -> (usize, Vec<(&'static str, u64)>) {
    let profiles = profile_dirs(root);
    let categories = CATEGORIES
        .iter()
        .map(|(id, subpaths)| (*id, category_bytes(&profiles, subpaths)))
        .collect();
    (profiles.len(), categories)
}

fn clean_for_profiles(profiles: &[PathBuf], ids: &[String]) -> Result<(), String> {
    if profiles.is_empty() {
        return Ok(());
    }

    for (id, subpaths) in CATEGORIES {
        if !ids.iter().any(|selected| selected == id) {
            continue;
        }
        for profile_dir in profiles {
            for subpath in *subpaths {
                let target = profile::resolve_relative_path(profile_dir, subpath)
                    .map_err(|error| format!("Could not resolve cache path: {error}"))?;
                if !target.exists() {
                    continue;
                }
                if target.is_dir() {
                    if let Err(error) = fs::remove_dir_all(&target) {
                        return Err(format!("Could not clear {}: {error}", target.display()));
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
fn clean_root(root: &Path, ids: &[String]) -> Result<(), String> {
    clean_for_profiles(&profile_dirs(root), ids)
}

fn scan_selected(root: &Path, dir: &str) -> Result<Vec<(&'static str, u64)>, String> {
    let profile_dir = profile::resolve_profile_dir(root, dir)?;
    Ok(CATEGORIES
        .iter()
        .map(|(id, subpaths)| {
            (
                *id,
                category_bytes(std::slice::from_ref(&profile_dir), subpaths),
            )
        })
        .collect())
}

fn clean_selected(root: &Path, dir: &str, ids: &[String]) -> Result<(), String> {
    let profile_dir = profile::resolve_profile_dir(root, dir)?;
    clean_for_profiles(&[profile_dir], ids)
}

fn chrome_running() -> bool {
    let output = std::process::Command::new("ps")
        .args(["-axo", "comm="])
        .output();
    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).lines().any(|line| {
            let command = line.trim();
            command == "Google Chrome"
                || command.ends_with("/Google Chrome.app/Contents/MacOS/Google Chrome")
        }),
        Err(_) => false,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheCategory {
    pub id: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStatus {
    pub chrome_found: bool,
    pub profile_count: usize,
    pub running: bool,
    pub categories: Vec<CacheCategory>,
    pub profile_name: String,
}

#[tauri::command]
pub fn cache_status(profile_dir: Option<String>) -> Result<CacheStatus, String> {
    let root = chrome_root()?;
    let chrome_found = root.is_dir();
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    let profile_count = profile::profiles(&root).len();
    let categories = scan_selected(&root, &selected.dir)?;
    Ok(CacheStatus {
        chrome_found,
        profile_count,
        running: chrome_running(),
        categories: categories
            .into_iter()
            .map(|(id, bytes)| CacheCategory {
                id: id.to_string(),
                bytes,
            })
            .collect(),
        profile_name: selected.name,
    })
}

#[tauri::command]
pub fn clean_cache(ids: Vec<String>, profile_dir: Option<String>) -> Result<CacheStatus, String> {
    // A custom root is a test/isolated profile; the user's main Chrome being
    // open must not block cleaning an unrelated folder.
    let isolated = std::env::var_os("CHROMIFY_CHROME_ROOT").is_some();
    if !isolated && chrome_running() {
        return Err("Chrome is running. Quit it first, then clean the cache.".to_string());
    }
    let allowed: Vec<String> = CATEGORIES
        .iter()
        .map(|(id, _)| id.to_string())
        .filter(|id| ids.iter().any(|selected| selected == id))
        .collect();
    if allowed.is_empty() {
        return Err("Select at least one cache category.".to_string());
    }

    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    clean_selected(&root, &selected.dir, &allowed)?;
    cache_status(Some(selected.dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_file(path: &Path, size: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![0u8; size]).unwrap();
    }

    fn fixture(root: &Path) {
        let default = root.join("Default");
        write_file(&default.join("Cache/data_0"), 1000);
        write_file(&default.join("Code Cache/js/data_1"), 500);
        write_file(&default.join("GPUCache/data_2"), 250);
        write_file(&default.join("Service Worker/CacheStorage/data_3"), 4000);
        write_file(&default.join("Service Worker/ScriptCache/data_4"), 100);
        // Protected data that must survive every clean.
        write_file(&default.join("Login Data"), 64);
        write_file(&default.join("Cookies"), 64);
        write_file(&default.join("Bookmarks"), 64);
        write_file(&default.join("History"), 64);
        write_file(&default.join("Extensions/abc/manifest.json"), 64);

        let profile = root.join("Profile 1");
        write_file(&profile.join("Cache/data_0"), 2000);
        write_file(&profile.join("Login Data"), 64);
    }

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "chromify-cache-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scan_sums_each_category_across_profiles() {
        let root = temp_root("scan");
        fixture(&root);

        let (profiles, categories) = scan_root(&root);
        assert_eq!(profiles, 2);
        let cache = categories.iter().find(|(id, _)| *id == "cache").unwrap().1;
        let workers = categories.iter().find(|(id, _)| *id == "serviceWorker").unwrap().1;
        assert_eq!(cache, 1000 + 500 + 250 + 2000);
        assert_eq!(workers, 4000 + 100);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clean_removes_only_selected_categories_and_keeps_user_data() {
        let root = temp_root("clean");
        fixture(&root);
        let default = root.join("Default");

        clean_root(&root, &["cache".to_string()]).unwrap();

        assert!(!default.join("Cache").exists());
        assert!(!default.join("Code Cache").exists());
        assert!(!default.join("GPUCache").exists());
        // Service worker data was not selected, so it stays.
        assert!(default.join("Service Worker/CacheStorage/data_3").exists());
        // User data always survives.
        for protected in ["Login Data", "Cookies", "Bookmarks", "History"] {
            assert!(default.join(protected).exists(), "{protected} was removed");
        }
        assert!(default.join("Extensions/abc/manifest.json").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clean_all_selected_categories_leaves_no_cache_bytes() {
        let root = temp_root("all");
        fixture(&root);

        clean_root(
            &root,
            &["cache".to_string(), "serviceWorker".to_string()],
        )
        .unwrap();

        let (_, categories) = scan_root(&root);
        assert!(categories.iter().all(|(_, bytes)| *bytes == 0));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cleaning_an_unknown_category_is_a_noop() {
        let root = temp_root("unknown");
        fixture(&root);
        let before = scan_root(&root);

        clean_root(&root, &["not-a-category".to_string()]).unwrap();
        let after = scan_root(&root);

        assert_eq!(before.1, after.1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn protected_relative_paths_are_never_listed() {
        for (_, subpaths) in CATEGORIES {
            for subpath in *subpaths {
                let lowered = subpath.to_lowercase();
                assert!(!lowered.contains("login data"));
                assert!(!lowered.contains("cookies"));
                assert!(!lowered.contains("bookmarks"));
                assert!(!lowered.contains("history"));
                assert!(!lowered.contains("extensions"));
            }
        }
    }

    /// Live clean against a copied profile:
    /// `CHROMIFY_LIVE_ROOT=/tmp/chromify-test-profile \
    ///  cargo test live_clean_custom_root -- --ignored --nocapture`
    #[test]
    #[ignore = "deletes cache folders in the root named by CHROMIFY_LIVE_ROOT"]
    fn live_clean_custom_root() {
        let root = PathBuf::from(
            std::env::var("CHROMIFY_LIVE_ROOT").expect("CHROMIFY_LIVE_ROOT is required"),
        );
        let before = scan_root(&root);
        eprintln!("before: profiles={} categories={:?}", before.0, before.1);
        clean_root(
            &root,
            &["cache".to_string(), "serviceWorker".to_string()],
        )
        .expect("clean");
        let after = scan_root(&root);
        eprintln!("after: profiles={} categories={:?}", after.0, after.1);
    }
}

#[cfg(test)]
mod stage1_regression_tests {
    use super::*;

    fn fixture(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "chromify-stage1-cache-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("chrome");
        let outside = base.join("outside");
        fs::create_dir_all(root.join("Default/Cache")).unwrap();
        fs::create_dir_all(outside.join("Cache")).unwrap();
        fs::write(root.join("Default/Cache/keep"), b"inside").unwrap();
        fs::write(outside.join("Cache/keep"), b"outside").unwrap();
        (base, root)
    }

    #[test]
    fn traversal_cannot_clean_outside_the_chrome_root() {
        let (base, root) = fixture("traversal");
        let outside = base.join("outside/Cache/keep");
        assert!(clean_selected(&root, "../outside", &["cache".to_string()]).is_err());
        assert_eq!(fs::read(outside).unwrap(), b"outside");
        assert!(root.join("Default/Cache/keep").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_profile_cannot_be_cleaned() {
        use std::os::unix::fs::symlink;

        let (base, root) = fixture("symlink");
        let outside = base.join("outside/Cache/keep");
        fs::remove_dir_all(root.join("Default")).unwrap();
        symlink(base.join("outside"), root.join("Default")).unwrap();
        assert!(clean_selected(&root, "Default", &["cache".to_string()]).is_err());
        assert_eq!(fs::read(outside).unwrap(), b"outside");
        let _ = fs::remove_dir_all(base);
    }
}
