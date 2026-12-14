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

fn status_at(dir: &Path) -> GoogleAgentsStatus {
    let mut agents = Vec::new();
    if let Ok(read) = fs::read_dir(dir) {
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !managed_name(&name) || !entry.path().is_file() {
                continue;
            }
            agents.push(GoogleAgent {
                label: label_of(&name),
                file_name: name.clone(),
                active: is_active(&name),
            });
        }
    }
    agents.sort_by(|a, b| a.file_name.cmp(&b.file_name));

    let active_count = agents.iter().filter(|agent| agent.active).count();
    let disabled_count = agents.len() - active_count;
    GoogleAgentsStatus {
        agents,
        active_count,
        disabled_count,
    }
}

/// Renames active property lists to `.plist.disabled` (a reversible state) and
/// unloads the matching launchd job. A missing job is not an error: only the
/// file rename is required for the change to survive a reboot.
fn disable_at(dir: &Path, bootout: &dyn Fn(&str)) -> Result<GoogleAgentsStatus, String> {
    let status = status_at(dir);
    for agent in status.agents.iter().filter(|agent| agent.active) {
        let from = dir.join(&agent.file_name);
        let to = dir.join(format!("{}{DISABLED_SUFFIX}", agent.file_name));
        fs::rename(&from, &to)
            .map_err(|error| format!("Could not disable {}: {error}", agent.file_name))?;
        bootout(&agent.label);
    }
    Ok(status_at(dir))
}

/// Restores `.plist.disabled` files and loads them again. If launchd refuses a
/// file, the rename is reverted so the previous state is preserved.
fn enable_at(
    dir: &Path,
    bootstrap: &dyn Fn(&str, &Path) -> Result<(), String>,
) -> Result<GoogleAgentsStatus, String> {
    let status = status_at(dir);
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
            let _ = fs::rename(&to, &from);
            return Err(error);
        }
    }
    Ok(status_at(dir))
}

fn uid() -> String {
    Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "501".to_string())
}

fn bootout(label: &str) {
    let _ = Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{}/{label}", uid())])
        .status();
}

fn bootstrap(label: &str, path: &Path) -> Result<(), String> {
    let status = Command::new("/bin/launchctl")
        .args(["bootstrap", &format!("gui/{}", uid())])
        .arg(path)
        .status()
        .map_err(|error| format!("Could not load Google background agent “{label}”: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "launchd refused to load Google background agent “{label}”."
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
pub fn google_agents_status() -> GoogleAgentsStatus {
    agents_dir()
        .map(|dir| status_at(&dir))
        .unwrap_or(GoogleAgentsStatus {
            agents: Vec::new(),
            active_count: 0,
            disabled_count: 0,
        })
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

        let status = status_at(&dir);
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
        let status = disable_at(&dir, &|label| unloaded.borrow_mut().push(label.to_string()))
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
