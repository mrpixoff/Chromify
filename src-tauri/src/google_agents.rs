use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Google keeps its background updater alive through per-user LaunchAgents.
/// Chromify only manages these two families; nothing else is touched.
const PREFIXES: &[&str] = &["com.google.keystone.", "com.google.GoogleUpdater."];
const DISABLED_SUFFIX: &str = ".disabled";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAgent {
    pub label: String,
    pub file_name: String,
    pub active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAgentsStatus {
    pub agents: Vec<GoogleAgent>,
    pub active_count: usize,
    pub disabled_count: usize,
}

fn agents_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("CHROMIFY_LAUNCH_AGENTS_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home).join("Library").join("LaunchAgents"))
}

fn managed_name(name: &str) -> bool {
    PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        && (name.ends_with(".plist") || name.ends_with(".plist.disabled"))
}

fn label_of(name: &str) -> String {
    name.trim_end_matches(DISABLED_SUFFIX)
        .trim_end_matches(".plist")
        .to_string()
}

fn is_active(name: &str) -> bool {
    name.ends_with(".plist")
}

fn empty_status() -> GoogleAgentsStatus {
    GoogleAgentsStatus {
        agents: Vec::new(),
        active_count: 0,
        disabled_count: 0,
    }
}

fn status_at(dir: &Path) -> Result<GoogleAgentsStatus, String> {
    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(empty_status()),
        Err(error) => return Err(format!("Could not read LaunchAgents folder {}: {error}", dir.display())),
    };
    let mut agents = Vec::new();
    for entry in read {
        let entry = entry.map_err(|error| format!("Could not inspect a LaunchAgent: {error}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !managed_name(&name) {
            continue;
        }
        let metadata = fs::metadata(entry.path())
            .map_err(|error| format!("Could not inspect LaunchAgent {name}: {error}"))?;
        if !metadata.is_file() {
            continue;
        }
        agents.push(GoogleAgent {
            label: label_of(&name),
            file_name: name.clone(),
            active: is_active(&name),
        });
    }
    agents.sort_by(|a, b| a.file_name.cmp(&b.file_name));

    let active_count = agents.iter().filter(|agent| agent.active).count();
    let disabled_count = agents.len() - active_count;
    Ok(GoogleAgentsStatus {
        agents,
        active_count,
        disabled_count,
    })
}

/// Renames active property lists to `.plist.disabled` (a reversible state) and
/// unloads the matching launchd job. A missing job is not an error: only the
/// file rename is required for the change to survive a reboot.
fn disable_at(
    dir: &Path,
    bootout: &dyn Fn(&str) -> Result<(), String>,
) -> Result<GoogleAgentsStatus, String> {
    let status = status_at(dir)?;
    for agent in status.agents.iter().filter(|agent| agent.active) {
        let from = dir.join(&agent.file_name);
        let to = dir.join(format!("{}{DISABLED_SUFFIX}", agent.file_name));
        fs::rename(&from, &to)
            .map_err(|error| format!("Could not disable {}: {error}", agent.file_name))?;
        if let Err(error) = bootout(&agent.label) {
            return match fs::rename(&to, &from) {
                Ok(()) => Err(error),
                Err(rollback) => Err(format!(
                    "{error}; could not restore the LaunchAgent file after bootout failed: {rollback}"
                )),
            };
        }
    }
    status_at(dir)
}

/// Restores `.plist.disabled` files and loads them again. If launchd refuses a
/// file, the rename is reverted so the previous state is preserved.
fn enable_at(
    dir: &Path,
    bootstrap: &dyn Fn(&str, &Path) -> Result<(), String>,
) -> Result<GoogleAgentsStatus, String> {
    let status = status_at(dir)?;
    for agent in status.agents.iter().filter(|agent| !agent.active) {
        let from = dir.join(&agent.file_name);
        let file_name = agent
            .file_name
            .trim_end_matches(DISABLED_SUFFIX)
            .to_string();
        let to = dir.join(&file_name);
        fs::rename(&from, &to)
            .map_err(|error| format!("Could not re-enable {}: {error}", agent.file_name))?;
        if let Err(error) = bootstrap(&agent.label, &to) {
            return match fs::rename(&to, &from) {
                Ok(()) => Err(error),
                Err(rollback) => Err(format!(
                    "{error}; could not restore the disabled LaunchAgent file: {rollback}"
                )),
            };
        }
    }
    status_at(dir)
}

fn uid() -> Result<String, String> {
    let output = Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .map_err(|error| format!("Could not determine the macOS user id: {error}"))?;
    if !output.status.success() {
        return Err("Could not determine the macOS user id: id failed.".to_string());
    }
    let uid = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if uid.is_empty() {
        Err("Could not determine the macOS user id: id returned an empty value.".to_string())
    } else {
        Ok(uid)
    }
}

fn missing_launchd_job(detail: &str) -> bool {
    let detail = detail.to_ascii_lowercase();
    detail.contains("could not find specified service")
        || detail.contains("no such process")
        || detail.contains("no such file or directory")
        || detail.contains("not found")
}

fn bootout(label: &str) -> Result<(), String> {
    let output = Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{}/{label}", uid()?)])
        .output()
        .map_err(|error| format!("Could not unload Google background agent “{label}”: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let detail = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    if missing_launchd_job(&detail) {
        // Disabling a plist is still useful when launchd never loaded it.
        return Ok(());
    }
    Err(format!(
        "launchd refused to unload Google background agent “{label}” (status {}): {}",
        output.status,
        detail.trim()
    ))
}

fn bootstrap(label: &str, path: &Path) -> Result<(), String> {
    let output = Command::new("/bin/launchctl")
        .args(["bootstrap", &format!("gui/{}", uid()?)])
        .arg(path)
        .output()
        .map_err(|error| format!("Could not load Google background agent “{label}”: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "launchd refused to load Google background agent “{label}” (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub fn set_enabled(enabled: bool) -> Result<GoogleAgentsStatus, String> {
    let dir = agents_dir()?;
    if enabled {
        enable_at(&dir, &bootstrap)
    } else {
        disable_at(&dir, &bootout)
    }
}

/// `Reset All` re-enables every Google agent Chromify disabled earlier.
pub fn reset() -> Result<GoogleAgentsStatus, String> {
    set_enabled(true)
}

#[tauri::command]
pub fn google_agents_status() -> Result<GoogleAgentsStatus, String> {
    status_at(&agents_dir()?)
}

#[tauri::command]
pub fn set_google_agents(enabled: bool) -> Result<GoogleAgentsStatus, String> {
    set_enabled(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "chromify-google-agents-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(dir: &Path, name: &str) {
        fs::write(dir.join(name), b"plist").unwrap();
    }

    #[test]
    fn status_lists_only_google_agents_and_counts_active_and_disabled() {
        let dir = fixture("status");
        touch(&dir, "com.google.keystone.agent.plist");
        touch(&dir, "com.google.keystone.xpcservice.plist.disabled");
        touch(&dir, "com.google.GoogleUpdater.agent.plist");
        touch(&dir, "com.chromify.sync-check.plist");
        touch(&dir, "com.apple.other.plist");

        let status = status_at(&dir).unwrap();
        assert_eq!(status.agents.len(), 3);
        assert_eq!(status.active_count, 2);
        assert_eq!(status.disabled_count, 1);
        assert_eq!(status.agents[0].label, "com.google.GoogleUpdater.agent");
        assert!(status.agents[0].active);
        assert_eq!(status.agents[1].label, "com.google.keystone.agent");
        assert_eq!(status.agents[2].label, "com.google.keystone.xpcservice");
        assert!(!status.agents[2].active);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn disable_unloads_and_disables_only_google_agents_reversibly() {
        let dir = fixture("disable");
        touch(&dir, "com.google.keystone.agent.plist");
        touch(&dir, "com.google.GoogleUpdater.xpc.plist");
        touch(&dir, "com.chromify.sync-check.plist");

        let unloaded = RefCell::new(Vec::new());
        let status = disable_at(
            &dir,
            &|label| {
                unloaded.borrow_mut().push(label.to_string());
                Ok(())
            },
        )
        .expect("disable");

        assert_eq!(status.active_count, 0);
        assert_eq!(status.disabled_count, 2);
        assert_eq!(
            *unloaded.borrow(),
            vec![
                "com.google.GoogleUpdater.xpc".to_string(),
                "com.google.keystone.agent".to_string()
            ]
        );
        assert!(dir.join("com.google.keystone.agent.plist.disabled").is_file());
        assert!(dir
            .join("com.google.GoogleUpdater.xpc.plist.disabled")
            .is_file());
        // Unrelated agents and Chromify's own agent are untouched.
        assert!(dir.join("com.chromify.sync-check.plist").is_file());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_bootout_restores_the_active_plist() {
        let dir = fixture("bootout-failure");
        touch(&dir, "com.google.keystone.agent.plist");

        let result = disable_at(&dir, &|_| Err("launchctl failed".to_string()));
        assert!(result.is_err());
        assert!(dir.join("com.google.keystone.agent.plist").is_file());
        assert!(!dir
            .join("com.google.keystone.agent.plist.disabled")
            .exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn re_enable_restores_file_names_and_rolls_back_a_failed_bootstrap() {
        let dir = fixture("enable");
        touch(&dir, "com.google.keystone.agent.plist.disabled");
        touch(&dir, "com.google.GoogleUpdater.agent.plist.disabled");

        let loaded = RefCell::new(Vec::new());
        let status = enable_at(&dir, &|label, path| {
            loaded.borrow_mut().push((label.to_string(), path.to_path_buf()));
            Ok(())
        })
        .expect("enable");

        assert_eq!(status.active_count, 2);
        assert_eq!(status.disabled_count, 0);
        assert_eq!(loaded.borrow().len(), 2);
        assert!(dir.join("com.google.keystone.agent.plist").is_file());
        assert!(dir.join("com.google.GoogleUpdater.agent.plist").is_file());

        // A failure must put the file back into the disabled state.
        touch(&dir, "com.google.keystone.xpcservice.plist.disabled");
        let result = enable_at(&dir, &|_, _| Err("launchd refused".to_string()));
        assert!(result.is_err());
        assert!(dir
            .join("com.google.keystone.xpcservice.plist.disabled")
            .is_file());
        assert!(!dir.join("com.google.keystone.xpcservice.plist").is_file());

        let _ = fs::remove_dir_all(&dir);
    }
}
