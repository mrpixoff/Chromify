use crate::bangs;
use crate::state::{self, SnapshotBang, SyncState};
use plist::{Dictionary, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const LABEL: &str = "com.chromify.sync-check";
const AGENT_FILE: &str = "com.chromify.sync-check.plist";
const INTERVAL_SECS: i64 = 21_600;
const DEFAULT_PROGRAM: &str = "/Applications/Chromify.app/Contents/MacOS/chromify";

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0)
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())
}

fn agent_path() -> Result<PathBuf, String> {
    Ok(home()?.join("Library").join("LaunchAgents").join(AGENT_FILE))
}

fn program_path() -> String {
    std::env::var("CHROMIFY_AGENT_PROGRAM").unwrap_or_else(|_| DEFAULT_PROGRAM.to_string())
}

/// Builds the LaunchAgent property list. Kept separate so tests can inspect it
/// without touching the real LaunchAgents folder.
fn build_plist(program: &str) -> Value {
    let mut dict = Dictionary::new();
    dict.insert("Label".to_string(), Value::String(LABEL.to_string()));
    dict.insert(
        "ProgramArguments".to_string(),
        Value::Array(vec![
            Value::String(program.to_string()),
            Value::String("--check-sync".to_string()),
        ]),
    );
    dict.insert("StartInterval".to_string(), Value::Integer(INTERVAL_SECS.into()));
    dict.insert("RunAtLoad".to_string(), Value::Boolean(false));
    dict.insert("KeepAlive".to_string(), Value::Boolean(false));
    Value::Dictionary(dict)
}

pub fn enabled() -> Result<bool, String> {
    let path = agent_path()?;
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err("The Chromify LaunchAgent path is not a regular file.".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Could not inspect the Chromify LaunchAgent: {error}")),
    }
}

pub fn set_enabled(on: bool) -> Result<bool, String> {
    if on {
        install()?;
    } else {
        remove()?;
    }
    enabled()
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

fn bootout() -> Result<(), String> {
    let output = Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{}/{LABEL}", uid()?)])
        .output()
        .map_err(|error| format!("Could not unload the Chromify LaunchAgent: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let detail = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    if missing_launchd_job(&detail) {
        return Ok(());
    }
    Err(format!(
        "launchd refused to unload the Chromify LaunchAgent (status {}): {}",
        output.status,
        detail.trim()
    ))
}

fn bootstrap(path: &Path) -> Result<(), String> {
    let output = Command::new("/bin/launchctl")
        .args(["bootstrap", &format!("gui/{}", uid()?)])
        .arg(path)
        .output()
        .map_err(|error| format!("Could not load the LaunchAgent: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "launchd refused to load the Chromify LaunchAgent (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn install() -> Result<(), String> {
    let path = agent_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create LaunchAgents: {error}"))?;
    }

    let mut bytes = Vec::new();
    build_plist(&program_path())
        .to_writer_xml(&mut bytes)
        .map_err(|error| format!("Could not encode the LaunchAgent: {error}"))?;
    state::write_atomic(&path, &bytes)
        .map_err(|error| format!("Could not write the LaunchAgent: {error}"))?;

    // Replace an existing job so launchd picks up the current plist. A job
    // that was never loaded is harmless; every other bootout error is fatal.
    bootout()?;
    if let Err(error) = bootstrap(&path) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(())
}

pub fn remove() -> Result<(), String> {
    let path = agent_path()?;
    bootout()?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Could not remove the LaunchAgent: {error}")),
    }
}

fn system_is_russian() -> Result<bool, String> {
    let output = Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLocale"])
        .output()
        .map_err(|error| format!("Could not read the macOS locale: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not read the macOS locale (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim()
        .to_lowercase()
        .starts_with("ru"))
}

fn notification_text(count: usize) -> Result<String, String> {
    if system_is_russian()? {
        Ok(format!("{count} !бэнгов пропали из Chrome. Откройте Chromify, чтобы восстановить."))
    } else {
        Ok(format!("{count} !bangs disappeared from Chrome. Open Chromify to restore them."))
    }
}

fn notify(count: usize) -> Result<(), String> {
    let text = notification_text(count)?
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let script = format!(
        "display notification \"{text}\" with title \"Chromify\" sound name \"default\""
    );
    let status = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()
        .map_err(|error| format!("Could not display the sync notification: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("macOS refused to display the sync notification (status {status})."))
    }
}

/// Returns the fingerprint that should trigger a notification, or `None` when
/// nothing is missing or the same discrepancy was already announced.
fn notification_fingerprint(previous: Option<&str>, missing: &[SnapshotBang]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let current = state::fingerprint(missing.iter().map(|bang| bang.keyword.as_str()));
    state::should_notify(previous, &current).then_some(current)
}

/// Runs inside `chromify --check-sync`: no window, one comparison, maybe one
/// notification, then exit.
pub fn check_sync() -> Result<usize, String> {
    let config = state::config_dir()?;
    // Keep the database read, decision, notification, and bookkeeping write in
    // one interprocess transaction. Otherwise a process can notify about a
    // discrepancy that another process has already resolved while it waited.
    state::with_state_lock(&config, || {
        let missing = bangs::missing_bangs()?;
        if missing.is_empty() {
            state::clear_sync_state_unlocked_for_update(&config)?;
            return Ok(0);
        }

        let previous = state::load_sync_state_for_update(&config)?;
        let Some(fingerprint) =
            notification_fingerprint(previous.last_fingerprint.as_deref(), &missing)
        else {
            return Ok(0);
        };

        notify(missing.len())?;
        state::save_sync_state_unlocked(
            &config,
            &SyncState {
                last_fingerprint: Some(fingerprint),
                last_notified_at: Some(now_secs()),
            },
        )?;
        Ok(missing.len())
    })
}

#[tauri::command]
pub fn sync_agent_status() -> Result<bool, String> {
    enabled()
}

#[tauri::command]
pub fn set_sync_agent(enabled: bool) -> Result<bool, String> {
    set_enabled(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn plist_has_the_expected_label_interval_and_program() {
        let program = "/Applications/Chromify.app/Contents/MacOS/chromify";
        let value = build_plist(program);

        let mut bytes = Vec::new();
        value.to_writer_xml(&mut bytes).unwrap();
        let parsed = Value::from_reader(std::io::Cursor::new(bytes)).unwrap();
        let dict = parsed.as_dictionary().unwrap();

        assert_eq!(dict.get("Label").unwrap().as_string(), Some(LABEL));
        assert_eq!(
            dict.get("StartInterval").unwrap().as_signed_integer(),
            Some(INTERVAL_SECS)
        );
        assert_eq!(dict.get("RunAtLoad").unwrap().as_boolean(), Some(false));
        let args = dict.get("ProgramArguments").unwrap().as_array().unwrap();
        assert_eq!(args.len(), 2);
        assert_eq!(args[0].as_string(), Some(program));
        assert_eq!(args[1].as_string(), Some("--check-sync"));
    }

    #[test]
    fn the_same_discrepancy_is_announced_only_once() {
        let missing = vec![bang("!yt"), bang("!gh")];
        let fingerprint = notification_fingerprint(None, &missing).expect("first notice");
        assert_eq!(notification_fingerprint(Some(&fingerprint), &missing), None);

        let different = vec![bang("!yt")];
        assert!(notification_fingerprint(Some(&fingerprint), &different).is_some());
        assert_eq!(notification_fingerprint(Some(&fingerprint), &[]), None);
    }
}
