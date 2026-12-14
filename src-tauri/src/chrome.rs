use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CHROME_APP: &str = "/Applications/Google Chrome.app";
const CHROME_BINARY: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const EPHEMERAL_PREFIX: &str = "chromify-ephemeral";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChromeStatus {
    pub running: bool,
    pub version: Option<String>,
}

impl ChromeStatus {
    fn current() -> Self {
        Self {
            running: chrome_is_running(),
            version: installed_version(),
        }
    }
}

#[tauri::command]
pub fn chrome_status() -> ChromeStatus {
    ChromeStatus::current()
}

#[tauri::command]
pub async fn restart_chrome() -> Result<ChromeStatus, String> {
    tauri::async_runtime::spawn_blocking(restart_chrome_blocking)
        .await
        .map_err(|error| format!("restart task failed: {error}"))?
}

#[tauri::command]
pub async fn launch_ephemeral_window() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(launch_ephemeral_blocking)
        .await
        .map_err(|error| format!("ephemeral window task failed: {error}"))?
}

fn ephemeral_dir(base: &Path, stamp: u128) -> PathBuf {
    base.join(format!("{EPHEMERAL_PREFIX}-{stamp}"))
}

fn ephemeral_args(dir: &Path) -> Vec<String> {
    vec![
        "-W".to_string(),
        "-na".to_string(),
        "Google Chrome".to_string(),
        "--args".to_string(),
        format!("--user-data-dir={}", dir.display()),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
    ]
}

/// Waits for Chrome to exit, then deletes the throwaway profile. Kept as a
/// separate helper so cleanup can be tested without launching a browser.
fn cleanup_when<F>(dir: PathBuf, wait: F)
where
    F: FnOnce(),
{
    wait();
    let _ = fs::remove_dir_all(&dir);
}

fn launch_ephemeral_blocking() -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let dir = ephemeral_dir(Path::new("/tmp"), stamp);
    fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create the ephemeral profile: {error}"))?;

    let mut child = Command::new("open")
        .args(ephemeral_args(&dir))
        .spawn()
        .map_err(|error| {
            let _ = fs::remove_dir_all(&dir);
            format!("could not open Google Chrome: {error}")
        })?;

    let cleanup_dir = dir.clone();
    thread::spawn(move || {
        cleanup_when(cleanup_dir, move || {
            let _ = child.wait();
        });
    });

    Ok(dir.to_string_lossy().into_owned())
}

fn restart_chrome_blocking() -> Result<ChromeStatus, String> {
    if chrome_is_running() {
        // A graceful SIGTERM lets Chrome finish writing its profile.
        let _ = Command::new("killall")
            .args(["-TERM", "Google Chrome"])
            .status();

        let deadline = Instant::now() + Duration::from_secs(8);
        while chrome_is_running() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(180));
        }

        if chrome_is_running() {
            return Err("Google Chrome did not close in time. Quit it manually and try again."
                .to_string());
        }
    }

    let status = Command::new("open")
        .args(["-a", "Google Chrome"])
        .status()
        .map_err(|error| format!("could not open Google Chrome: {error}"))?;

    if !status.success() {
        return Err("macOS could not launch Google Chrome. Is it installed?".to_string());
    }

    let deadline = Instant::now() + Duration::from_secs(8);
    while !chrome_is_running() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(120));
    }

    Ok(ChromeStatus::current())
}

fn chrome_is_running() -> bool {
    let output = match Command::new("ps").args(["-axo", "comm="]).output() {
        Ok(output) => output,
        Err(_) => return false,
    };

    process_list_has_chrome(&String::from_utf8_lossy(&output.stdout))
}

/// Public wrapper used by the snapshot restore flow and the background check.
pub fn is_running() -> bool {
    chrome_is_running()
}

/// Asks Chrome to quit gracefully. Never escalates to SIGKILL.
pub fn quit() {
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", "tell application \"Google Chrome\" to quit"])
        .status();
}

/// Waits for the main Chrome process to exit, polling the injected predicate.
pub fn wait_until_closed<F>(timeout: Duration, is_running: &F) -> Result<(), String>
where
    F: Fn() -> bool,
{
    let deadline = Instant::now() + timeout;
    while is_running() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(200));
    }
    if is_running() {
        Err("Google Chrome did not close in time. Quit it manually and try again.".to_string())
    } else {
        Ok(())
    }
}

pub fn open() -> Result<(), String> {
    let status = Command::new("open")
        .args(["-a", "Google Chrome"])
        .status()
        .map_err(|error| format!("could not open Google Chrome: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("macOS could not launch Google Chrome. Is it installed?".to_string())
    }
}

/// Matches only the main browser process, never helpers such as
/// "Google Chrome Helper (Renderer)".
fn process_list_has_chrome(processes: &str) -> bool {
    processes.lines().any(|line| {
        let command = line.trim().trim_end_matches('\0');
        command == "Google Chrome"
            || command == CHROME_BINARY
            || command.ends_with("/Google Chrome.app/Contents/MacOS/Google Chrome")
    })
}

fn installed_version() -> Option<String> {
    if !Path::new(CHROME_APP).exists() {
        return None;
    }

    let output = Command::new("defaults")
        .args([
            "read",
            "/Applications/Google Chrome.app/Contents/Info",
            "CFBundleShortVersionString",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!version.is_empty()).then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_main_browser_and_nothing_else() {
        let processes = "\
/usr/libexec/launchd
/Applications/Google Chrome.app/Contents/MacOS/Google Chrome
/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)
";
        assert!(process_list_has_chrome(processes));
    }

    #[test]
    fn ignores_helpers_and_unrelated_apps() {
        let processes = "\
/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper
/Applications/Safari.app/Contents/MacOS/Safari
/usr/libexec/Google Chrome Helper (GPU)
";
        assert!(!process_list_has_chrome(processes));
    }

    #[test]
    fn detects_bare_process_name_and_empty_input() {
        assert!(process_list_has_chrome("Finder\nGoogle Chrome\n"));
        assert!(!process_list_has_chrome(""));
    }

    #[test]
    fn status_shape_is_stable_for_the_frontend() {
        let json = serde_json::to_value(ChromeStatus {
            running: true,
            version: Some("140.0.0.0".into()),
        })
        .unwrap();

        assert_eq!(json["running"], true);
        assert_eq!(json["version"], "140.0.0.0");
    }

    #[test]
    fn wait_until_closed_returns_once_chrome_is_gone() {
        assert!(wait_until_closed(Duration::from_millis(200), &|| false).is_ok());
    }

    #[test]
    fn wait_until_closed_times_out_and_reports_the_failure() {
        let error = wait_until_closed(Duration::from_millis(150), &|| true).unwrap_err();
        assert!(error.contains("did not close in time"));
    }

    #[test]
    fn ephemeral_profile_uses_a_unique_tmp_folder_and_isolated_flags() {
        let first = ephemeral_dir(Path::new("/tmp"), 1_700_000_000_000);
        let second = ephemeral_dir(Path::new("/tmp"), 1_700_000_000_001);
        assert_eq!(first, Path::new("/tmp/chromify-ephemeral-1700000000000"));
        assert_ne!(first, second);

        let args = ephemeral_args(&first);
        assert_eq!(args[0], "-W");
        assert_eq!(args[1], "-na");
        assert_eq!(args[2], "Google Chrome");
        assert_eq!(
            args[4],
            "--user-data-dir=/tmp/chromify-ephemeral-1700000000000"
        );
        assert!(args.contains(&"--no-first-run".to_string()));
        assert!(args.contains(&"--no-default-browser-check".to_string()));
    }

    #[test]
    fn cleanup_removes_the_folder_after_chrome_exits() {
        let base = std::env::temp_dir().join(format!(
            "chromify-ephemeral-test-{}",
            std::process::id()
        ));
        let dir = base.join("profile");
        fs::create_dir_all(&dir).unwrap();
        assert!(dir.is_dir());

        let waited = std::cell::Cell::new(false);
        cleanup_when(dir.clone(), || waited.set(true));

        assert!(waited.get());
        assert!(!dir.exists(), "the ephemeral folder must be removed");
        let _ = fs::remove_dir_all(&base);
    }
}
