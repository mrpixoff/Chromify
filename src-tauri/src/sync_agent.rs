use crate::bangs;
use crate::state::{self, SnapshotBang, SyncState};
use plist::{Dictionary, Value};
use std::fs;
use std::path::PathBuf;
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

fn uid() -> String {
    Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "501".to_string())
}

pub fn enabled() -> bool {
    agent_path().map(|path| path.is_file()).unwrap_or(false)
}

pub fn set_enabled(on: bool) -> Result<bool, String> {
    if on {
        install()?;
    } else {
        remove()?;
    }
    Ok(enabled())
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
    fs::write(&path, bytes).map_err(|error| format!("Could not write the LaunchAgent: {error}"))?;

    // Replace an existing job so launchd picks up the current plist.
    let _ = Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{}/{LABEL}", uid())])
        .status();
    let status = Command::new("/bin/launchctl")
        .args(["bootstrap", &format!("gui/{}", uid())])
        .arg(&path)
        .status()
        .map_err(|error| format!("Could not load the LaunchAgent: {error}"))?;
    if !status.success() {
        let _ = fs::remove_file(&path);
        return Err("launchd refused to load the Chromify LaunchAgent.".to_string());
    }
    Ok(())
}

pub fn remove() -> Result<(), String> {
    let path = agent_path()?;
    let _ = Command::new("/bin/launchctl")
        .args(["bootout", &format!("gui/{}/{LABEL}", uid())])
        .status();
    if path.is_file() {
        fs::remove_file(&path)
            .map_err(|error| format!("Could not remove the LaunchAgent: {error}"))?;
    }
    Ok(())
}

fn system_is_russian() -> bool {
    Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLocale"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_lowercase())
        .map(|locale| locale.starts_with("ru"))
        .unwrap_or(false)
}

fn notification_text(count: usize) -> String {
    if system_is_russian() {
        format!("{count} !бэнгов пропали из Chrome. Откройте Chromify, чтобы восстановить.")
    } else {
        format!("{count} !bangs disappeared from Chrome. Open Chromify to restore them.")
    }
}

fn notify(count: usize) {
    let text = notification_text(count)
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let script = format!(
        "display notification \"{text}\" with title \"Chromify\" sound name \"default\""
    );
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status();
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
    let snapshot = state::load(&config);
    if snapshot.bangs.is_empty() {
        let _ = state::clear_sync_state(&config);
        return Ok(0);
    }

    let missing = bangs::missing_bangs()?;
    if missing.is_empty() {
        let _ = state::clear_sync_state(&config);
        return Ok(0);
    }

    let previous = state::load_sync_state(&config);
    let Some(fingerprint) =
        notification_fingerprint(previous.last_fingerprint.as_deref(), &missing)
    else {
        return Ok(0);
    };

    notify(missing.len());
    state::save_sync_state(
        &config,
        &SyncState {
            last_fingerprint: Some(fingerprint),
            last_notified_at: Some(now_secs()),
        },
    )?;
    Ok(missing.len())
}

#[tauri::command]
pub fn sync_agent_status() -> bool {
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
