use crate::state::{self, ResourceMode};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CHROME_APP: &str = "/Applications/Google Chrome.app";
const CHROME_BINARY: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const EPHEMERAL_PREFIX: &str = "chromify-ephemeral";
const EPHEMERAL_TRACK_FILE: &str = "ephemeral-profiles.json";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChromeStatus {
    pub running: bool,
    pub version: Option<String>,
}

impl ChromeStatus {
    fn current() -> Result<Self, String> {
        Ok(Self {
            running: try_is_running()?,
            version: installed_version()?,
        })
    }
}

#[tauri::command]
pub fn chrome_status() -> Result<ChromeStatus, String> {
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

fn remove_ephemeral_dir(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not remove ephemeral profile {}: {error}",
            dir.display()
        )),
    }
}

/// Waits for Chrome to exit, then deletes the throwaway profile. Kept as a
/// separate helper so cleanup can be tested without launching a browser.
/// The caller must retain tracking when either operation fails.
fn cleanup_when<F>(dir: PathBuf, wait: F) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String>,
{
    wait()?;
    remove_ephemeral_dir(&dir)
}

fn track_file(config: &Path) -> PathBuf {
    config.join(EPHEMERAL_TRACK_FILE)
}

fn read_tracked_ephemeral(file: &Path) -> Result<Vec<PathBuf>, String> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("Could not read the ephemeral profile list: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("Could not read the ephemeral profile list: {error}")),
    }
}

fn save_tracked_ephemeral(file: &Path, dirs: &[PathBuf]) -> Result<(), String> {
    if dirs.is_empty() {
        return match fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("Could not clear the ephemeral list: {error}")),
        };
    }
    let list: Vec<String> = dirs
        .iter()
        .map(|dir| dir.to_string_lossy().into_owned())
        .collect();
    let raw = serde_json::to_string_pretty(&list)
        .map_err(|error| format!("Could not encode the ephemeral list: {error}"))?;
    state::write_atomic(file, raw.as_bytes())
        .map_err(|error| format!("Could not save the ephemeral list: {error}"))
}

fn track_ephemeral(config: &Path, dir: &Path) -> Result<(), String> {
    let file = track_file(config);
    state::with_state_lock(config, || {
        let mut dirs = read_tracked_ephemeral(&file)?;
        if !dirs.iter().any(|tracked| tracked == dir) {
            dirs.push(dir.to_path_buf());
            save_tracked_ephemeral(&file, &dirs)?;
        }
        Ok(())
    })
}

fn untrack_ephemeral(config: &Path, dir: &Path) -> Result<(), String> {
    let file = track_file(config);
    state::with_state_lock(config, || {
        let mut dirs = read_tracked_ephemeral(&file)?;
        let before = dirs.len();
        dirs.retain(|tracked| tracked != dir);
        if dirs.len() != before {
            save_tracked_ephemeral(&file, &dirs)?;
        }
        Ok(())
    })
}

fn is_ephemeral_under(base: &Path, dir: &Path) -> bool {
    let prefix = format!("{EPHEMERAL_PREFIX}-");
    dir.parent() == Some(base)
        && dir
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(&prefix))
}

/// True when a `ps -axo command=` line belongs to a Chrome process started
/// with this throwaway profile.
fn args_use_profile(processes: &str, dir: &Path) -> bool {
    let needle = format!("--user-data-dir={}", dir.display());
    processes.lines().any(|line| {
        (line.contains("Google Chrome") || line.contains("chrome"))
            && line.split_whitespace().any(|arg| arg == needle)
    })
}

fn process_uses_profile(dir: &Path) -> Result<bool, String> {
    let output = Command::new("ps")
        .args(["-axo", "command="])
        .output()
        .map_err(|error| format!("Could not inspect ephemeral Chrome processes: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not inspect ephemeral Chrome processes (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(args_use_profile(
        &String::from_utf8_lossy(&output.stdout),
        dir,
    ))
}

/// Deletes tracked ephemeral profiles that no Chrome process is using anymore.
/// Entries that are still in use stay tracked for a later start.
fn cleanup_abandoned_in<F>(base: &Path, config: &Path, in_use: F) -> Result<usize, String>
where
    F: Fn(&Path) -> Result<bool, String>,
{
    let file = track_file(config);
    state::with_state_lock(config, || {
        let tracked = read_tracked_ephemeral(&file)?;
        let mut kept = Vec::new();
        let mut removed = 0;
        for dir in tracked {
            if !is_ephemeral_under(base, &dir) {
                // Ignore anything that is not a direct child of the temp folder.
                continue;
            }
            if in_use(&dir)? {
                kept.push(dir);
                continue;
            }
            match fs::symlink_metadata(&dir) {
                Ok(_) => {
                    remove_ephemeral_dir(&dir)?;
                    removed += 1;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(format!(
                        "Could not inspect ephemeral profile {}: {error}",
                        dir.display()
                    ));
                }
            }
        }
        save_tracked_ephemeral(&file, &kept)?;
        Ok(removed)
    })
}

/// Called once on app start. A still-running ephemeral Chrome window keeps its
/// profile for the next start; folders Chrome already left are removed.
pub fn cleanup_abandoned_ephemeral_profiles() -> Result<usize, String> {
    let config = state::config_dir()?;
    cleanup_abandoned_in(Path::new("/tmp"), &config, process_uses_profile)
}

fn launch_ephemeral_blocking() -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let dir = ephemeral_dir(Path::new("/tmp"), stamp);
    fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create the ephemeral profile: {error}"))?;

    let tracked_config = state::config_dir()?;
    track_ephemeral(&tracked_config, &dir)?;

    let mut child = match Command::new("open").args(ephemeral_args(&dir)).spawn() {
        Ok(child) => child,
        Err(error) => {
            if let Err(cleanup_error) = remove_ephemeral_dir(&dir) {
                // Keep the tracking entry so the next app start can retry.
                return Err(format!(
                    "could not open Google Chrome: {error}; {cleanup_error}; the profile remains tracked"
                ));
            }
            if let Err(untrack_error) = untrack_ephemeral(&tracked_config, &dir) {
                return Err(format!(
                    "could not open Google Chrome: {error}; could not update ephemeral tracking: {untrack_error}"
                ));
            }
            return Err(format!("could not open Google Chrome: {error}"));
        }
    };

    let cleanup_dir = dir.clone();
    thread::spawn(move || {
        let cleanup = cleanup_when(cleanup_dir.clone(), move || {
            child
                .wait()
                .map(|_| ())
                .map_err(|error| format!("Could not wait for ephemeral Chrome: {error}"))
        });
        if let Err(error) = cleanup {
            // Do not untrack a profile that may still be in use or could not
            // be removed; startup cleanup will retry it later.
            eprintln!("Could not clean up ephemeral Chrome profile: {error}");
            return;
        }
        if let Err(error) = untrack_ephemeral(&tracked_config, &cleanup_dir) {
            eprintln!("Could not update ephemeral profile tracking: {error}");
        }
    });

    Ok(dir.to_string_lossy().into_owned())
}

fn restart_chrome_blocking() -> Result<ChromeStatus, String> {
    if try_is_running()? {
        // A graceful SIGTERM lets Chrome finish writing its profile.
        let status = Command::new("killall")
            .args(["-TERM", "Google Chrome"])
            .status()
            .map_err(|error| format!("could not ask Chrome to quit: {error}"))?;
        if !status.success() {
            return Err(format!("could not ask Chrome to quit (status {status})."));
        }

        let deadline = Instant::now() + Duration::from_secs(8);
        while try_is_running()? && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(180));
        }

        if try_is_running()? {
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
    while !try_is_running()? && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(120));
    }

    ChromeStatus::current()
}

#[cfg(test)]
thread_local! {
    static CHROME_RUNNING_OVERRIDE: std::cell::RefCell<Option<Result<bool, String>>> =
        std::cell::RefCell::new(None);
}

#[cfg(test)]
pub(crate) fn set_chrome_running_override(value: Option<Result<bool, String>>) {
    CHROME_RUNNING_OVERRIDE.with(|slot| *slot.borrow_mut() = value);
}

/// Test-only RAII guard that tells the mutation guard that Chrome is closed.
/// Restores the real process probe when the test finishes (or panics).
#[cfg(test)]
pub(crate) struct ChromeClosedGuard;

#[cfg(test)]
impl ChromeClosedGuard {
    pub(crate) fn new() -> Self {
        set_chrome_running_override(Some(Ok(false)));
        Self
    }
}

#[cfg(test)]
impl Drop for ChromeClosedGuard {
    fn drop(&mut self) {
        set_chrome_running_override(None);
    }
}

/// Checks process state without converting an inspection failure into
/// `false`. The mutation guard uses this checked form directly.
pub(crate) fn try_is_running() -> Result<bool, String> {
    #[cfg(test)]
    if let Some(result) = CHROME_RUNNING_OVERRIDE.with(|slot| slot.borrow().clone()) {
        return result;
    }

    let output = Command::new("ps")
        .args(["-axo", "comm="])
        .output()
        .map_err(|error| format!("Could not inspect running Chrome processes: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not inspect running Chrome processes (ps status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(process_list_has_chrome(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

fn chrome_is_running() -> bool {
    // A boolean compatibility wrapper must fail closed: an unknown process
    // state is treated as running, never as permission to mutate Web Data.
    try_is_running().unwrap_or(true)
}

/// Public wrapper used by read-only status displays and background checks.
pub fn is_running() -> bool {
    chrome_is_running()
}

/// The single guard used before every live `Web Data` mutation. It deliberately
/// has no isolated-profile bypass: a test root is still a real database and an
/// inability to inspect Chrome is an error, not permission to write.
pub(crate) fn ensure_chrome_closed() -> Result<(), String> {
    ensure_chrome_closed_with(try_is_running)
}

pub(crate) const CHROME_RUNNING_UPDATE_MESSAGE: &str =
    "Close Google Chrome first (or click Restart) to update search engines.";

pub(crate) fn ensure_chrome_closed_with<F>(is_running: F) -> Result<(), String>
where
    F: FnOnce() -> Result<bool, String>,
{
    match is_running() {
        Ok(false) => Ok(()),
        Ok(true) => Err(CHROME_RUNNING_UPDATE_MESSAGE.to_string()),
        Err(_) => Err(CHROME_RUNNING_UPDATE_MESSAGE.to_string()),
    }
}

/// Asks Chrome to quit gracefully. Never escalates to SIGKILL.
pub fn quit() -> Result<(), String> {
    let status = Command::new("/usr/bin/osascript")
        .args(["-e", "tell application \"Google Chrome\" to quit"])
        .status()
        .map_err(|error| format!("Could not ask Chrome to quit: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("macOS refused to quit Chrome (status {status})."))
    }
}

/// Checked form used by restore: process-inspection errors are returned
/// immediately instead of being mistaken for a closed browser.
pub fn wait_until_closed_checked<F>(timeout: Duration, is_running: &F) -> Result<(), String>
where
    F: Fn() -> Result<bool, String>,
{
    let deadline = Instant::now() + timeout;
    let mut running = is_running()?;
    while running && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(200));
        running = is_running()?;
    }
    if running {
        Err("Google Chrome did not close in time. Quit it manually and try again.".to_string())
    } else {
        Ok(())
    }
}

/// Waits for the main Chrome process to exit, polling the injected predicate.
pub fn wait_until_closed<F>(timeout: Duration, is_running: &F) -> Result<(), String>
where
    F: Fn() -> bool,
{
    wait_until_closed_checked(timeout, &|| Ok(is_running()))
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

fn installed_version() -> Result<Option<String>, String> {
    if !Path::new(CHROME_APP).exists() {
        return Ok(None);
    }

    let output = Command::new("defaults")
        .args([
            "read",
            "/Applications/Google Chrome.app/Contents/Info",
            "CFBundleShortVersionString",
        ])
        .output()
        .map_err(|error| format!("Could not read the Chrome version: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not read the Chrome version (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version.is_empty() {
        Err("Could not read the Chrome version: defaults returned an empty value.".to_string())
    } else {
        Ok(Some(version))
    }
}

/// Parses `ps -axo pid=,comm=` output and returns only Chrome renderer PIDs.
fn renderer_pids_from(processes: &str) -> Vec<u32> {
    processes
        .lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(2, char::is_whitespace);
            let pid = parts.next()?.trim().parse::<u32>().ok()?;
            let command = parts.next()?.trim();
            command
                .ends_with("Google Chrome Helper (Renderer)")
                .then_some(pid)
        })
        .collect()
}

fn renderer_pids() -> Result<Vec<u32>, String> {
    let output = Command::new("ps")
        .args(["-axo", "pid=,comm="])
        .output()
        .map_err(|error| format!("Could not inspect Chrome renderer processes: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not inspect Chrome renderer processes (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(renderer_pids_from(&String::from_utf8_lossy(&output.stdout)))
}

/// `-b` moves a process to the Efficiency cores, `-B` to the Performance
/// cores. `auto` leaves the scheduler untouched.
fn scheduler_flag(mode: ResourceMode) -> Option<&'static str> {
    match mode {
        ResourceMode::Off | ResourceMode::Max => Some("-B"),
        ResourceMode::Eco => Some("-b"),
        ResourceMode::Auto => None,
    }
}

fn apply_scheduler_to<F>(mode: ResourceMode, pids: &[u32], mut run: F)
where
    F: FnMut(&str, u32),
{
    let Some(flag) = scheduler_flag(mode) else {
        return;
    };
    for pid in pids {
        run(flag, *pid);
    }
}

fn apply_scheduler_with<F>(mode: ResourceMode, mut run: F) -> Result<(), String>
where
    F: FnMut(&str, u32) -> Result<(), String>,
{
    let Some(flag) = scheduler_flag(mode) else {
        return Ok(());
    };
    for pid in renderer_pids()? {
        run(flag, pid)?;
    }
    Ok(())
}

/// Applies a scheduler hint to already-running renderers without sudo or
/// SIGKILL. Failures are returned rather than silently claiming success.
pub fn set_renderer_policy(mode: ResourceMode) -> Result<(), String> {
    apply_scheduler_with(mode, |flag, pid| {
        let status = Command::new("/usr/bin/taskpolicy")
            .args([flag, "-p", &pid.to_string()])
            .status()
            .map_err(|error| format!("Could not set renderer policy for PID {pid}: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!(
                "taskpolicy refused renderer policy for PID {pid} (status {status})."
            ))
        }
    })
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
    fn renderer_pids_include_only_renderer_helpers() {
        let processes = "\
  501 /Applications/Google Chrome.app/Contents/MacOS/Google Chrome
  502 /Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)
  503 /Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (GPU).app/Contents/MacOS/Google Chrome Helper (GPU)
  504 /Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)
";
        assert_eq!(renderer_pids_from(processes), vec![502, 504]);
        assert!(renderer_pids_from("  501 /usr/bin/finder\n").is_empty());
        assert!(renderer_pids_from("").is_empty());
    }

    #[test]
    fn scheduler_flags_match_the_resource_modes() {
        assert_eq!(scheduler_flag(ResourceMode::Off), Some("-B"));
        assert_eq!(scheduler_flag(ResourceMode::Auto), None);
        assert_eq!(scheduler_flag(ResourceMode::Eco), Some("-b"));
        assert_eq!(scheduler_flag(ResourceMode::Max), Some("-B"));

        let pids = [42, 43];
        let mut eco = Vec::new();
        apply_scheduler_to(ResourceMode::Eco, &pids, |flag, pid| {
            eco.push((flag.to_string(), pid));
        });
        assert_eq!(
            eco,
            vec![("-b".to_string(), 42), ("-b".to_string(), 43)]
        );

        let mut max = Vec::new();
        apply_scheduler_to(ResourceMode::Max, &pids, |flag, pid| {
            max.push((flag.to_string(), pid));
        });
        assert_eq!(
            max,
            vec![("-B".to_string(), 42), ("-B".to_string(), 43)]
        );

        let mut auto = Vec::new();
        apply_scheduler_to(ResourceMode::Auto, &pids, |flag, pid| {
            auto.push((flag.to_string(), pid));
        });
        assert!(auto.is_empty());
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
        cleanup_when(dir.clone(), || {
            waited.set(true);
            Ok(())
        })
        .unwrap();

        assert!(waited.get());
        assert!(!dir.exists(), "the ephemeral folder must be removed");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn failed_ephemeral_wait_keeps_the_profile_for_later_cleanup() {
        let base = std::env::temp_dir().join(format!(
            "chromify-ephemeral-wait-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("profile");
        fs::create_dir_all(&dir).unwrap();

        let result = cleanup_when(dir.clone(), || Err("wait failed".to_string()));
        assert!(result.is_err());
        assert!(dir.exists(), "a failed wait must not delete a live profile");
        remove_ephemeral_dir(&dir).unwrap();
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn abandoned_ephemeral_profiles_are_cleaned_and_in_use_ones_kept() {
        let base = std::env::temp_dir().join(format!(
            "chromify-ephemeral-cleanup-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let temp_root = base.join("tmp");
        let config = base.join("config");
        fs::create_dir_all(&temp_root).unwrap();
        fs::create_dir_all(&config).unwrap();

        let abandoned = temp_root.join("chromify-ephemeral-100");
        let active = temp_root.join("chromify-ephemeral-200");
        let unrelated = temp_root.join("not-ours");
        let outside = base.join("chromify-ephemeral-300");
        for dir in [&abandoned, &active, &unrelated, &outside] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("Preferences"), b"{}").unwrap();
        }

        let tracked = vec![
            abandoned.clone(),
            active.clone(),
            unrelated.clone(),
            outside.clone(),
        ];
        save_tracked_ephemeral(&track_file(&config), &tracked).unwrap();

        let removed = cleanup_abandoned_in(&temp_root, &config, |dir| Ok(dir == active)).unwrap();
        assert_eq!(removed, 1);
        assert!(!abandoned.exists());
        assert!(active.exists(), "a profile still used by Chrome is kept");
        assert!(unrelated.exists(), "non-ephemeral folders are never deleted");
        assert!(outside.exists(), "folders outside the temp root are never deleted");

        let remaining = read_tracked_ephemeral(&track_file(&config)).unwrap();
        assert_eq!(remaining, vec![active.clone()]);

        // Once Chrome is gone too, the next start removes it.
        assert_eq!(cleanup_abandoned_in(&temp_root, &config, |_| Ok(false)).unwrap(), 1);
        assert!(!active.exists());
        assert!(!track_file(&config).exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn process_args_detect_the_ephemeral_profile_flag() {
        let dir = Path::new("/tmp/chromify-ephemeral-1700000000000");
        let processes = "\
/Applications/Google Chrome.app/Contents/MacOS/Google Chrome --user-data-dir=/tmp/chromify-ephemeral-1700000000000 --no-first-run
/Applications/Google Chrome.app/Contents/MacOS/Google Chrome --user-data-dir=/tmp/chromify-ephemeral-999
";
        assert!(args_use_profile(processes, dir));
        assert!(!args_use_profile(processes, Path::new("/tmp/chromify-ephemeral-1")));
        assert!(!args_use_profile("/usr/bin/open -W -na Google Chrome", dir));
    }
}
