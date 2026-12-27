mod bangs;
mod backup;
mod cache;
mod chrome;
mod google_agents;
mod icon;
mod locale;
mod permissions;
mod policies;
mod profile;
mod state;
mod sync_agent;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ResetOutcome {
    policies: policies::PolicyStatus,
    icon_restored: bool,
    bangs_cleared: bool,
    agent_removed: bool,
    google_agents_restored: bool,
}

#[tauri::command]
fn reset_all() -> Result<ResetOutcome, String> {
    let mut errors = Vec::new();

    let agent_removed = match sync_agent::remove() {
        Ok(()) => true,
        Err(error) => {
            errors.push(format!("Could not remove the sync agent: {error}"));
            false
        }
    };
    let google_agents_restored = match google_agents::reset() {
        Ok(_) => true,
        Err(error) => {
            errors.push(format!("Could not restore Google agents: {error}"));
            false
        }
    };
    let policies = match policies::reset_policies() {
        Ok(status) => Some(status),
        Err(error) => {
            errors.push(format!("Could not reset Chrome policies: {error}"));
            None
        }
    };
    // Resource policies have their own switch: Reset All always returns it to
    // `off` and releases renderer processes from the efficiency class.
    if let Err(error) = policies::reset_resource_mode() {
        errors.push(format!("Could not reset resource policies: {error}"));
    }
    if let Err(error) = chrome::set_renderer_policy(state::ResourceMode::Off) {
        errors.push(format!("Could not reset renderer policies: {error}"));
    }
    let icon_restored = match icon::restore_icon() {
        Ok(_) => true,
        Err(error) => {
            errors.push(format!("Could not restore the Chrome icon: {error}"));
            false
        }
    };
    let bangs_cleared = match bangs::bangs_reset(None) {
        Ok(_) => true,
        Err(error) => {
            errors.push(format!("Could not clear bangs: {error}"));
            false
        }
    };

    // Do not return a successful-looking ResetOutcome when any subsystem
    // failed. Every subsystem was attempted so one error does not hide another.
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let Some(policies) = policies else {
        return Err("Reset All did not produce a policy status.".to_string());
    };
    Ok(ResetOutcome {
        policies,
        icon_restored,
        bangs_cleared,
        agent_removed,
        google_agents_restored,
    })
}

/// Entry point for the LaunchAgent: no Tauri window, compare once, notify at
/// most once per discrepancy, then exit.
pub fn check_sync_cli() {
    match sync_agent::check_sync() {
        Ok(count) if count > 0 => eprintln!("Chromify: {count} missing !bangs"),
        Ok(_) => {}
        Err(error) => eprintln!("Chromify sync check failed: {error}"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            chrome::chrome_status,
            chrome::restart_chrome,
            chrome::launch_ephemeral_window,
            profile::profiles_list,
            icon::preview_icon,
            icon::icon_status,
            icon::dock_icons,
            icon::apply_icon,
            icon::restore_icon,
            icon::icon_fallback,
            policies::policies_status,
            policies::set_policy,
            policies::reset_policies,
            policies::resource_mode_status,
            policies::set_resource_mode,
            google_agents::google_agents_status,
            google_agents::set_google_agents,
            cache::cache_status,
            cache::clean_cache,
            permissions::permissions_status,
            permissions::permissions_revoke,
            permissions::permissions_reset,
            bangs::bangs_status,
            bangs::bangs_add_custom,
            bangs::bangs_apply,
            bangs::bangs_reset,
            bangs::bangs_restore_missing,
            bangs::bangs_edit,
            bangs::bangs_delete_custom,
            bangs::bangs_export,
            bangs::bangs_import,
            backup::backup_status,
            backup::restore_from_backup,
            sync_agent::sync_agent_status,
            sync_agent::set_sync_agent,
            reset_all,
            locale::system_locale,
        ])
        .setup(|app| {
            // Clean up one-off Chrome profiles that previous runs could not
            // delete because Chromify exited before the Chrome window closed.
            if let Err(error) = chrome::cleanup_abandoned_ephemeral_profiles() {
                return Err(std::io::Error::other(error).into());
            }
            #[cfg(target_os = "macos")]
            {
                use tauri::Manager;
                if let Some(window) = app.get_webview_window("main") {
                    // The window itself is transparent; the native vibrancy
                    // layer configured in tauri.conf.json sits underneath.
                    let _ = window.set_shadow(true);
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Chromify");
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use std::process::Command;

    fn keywords() -> String {
        let root = std::path::PathBuf::from(
            std::env::var("CHROMIFY_CHROME_ROOT").expect("CHROMIFY_CHROME_ROOT is required"),
        );
        let db = profile::try_active_profile(&root)
            .expect("valid live Chrome profile")
            .path(&root)
            .expect("valid live Chrome profile")
            .join("Web Data");
        let db = db.to_string_lossy().into_owned();
        let output = Command::new("/usr/bin/sqlite3")
            .arg(&db)
            .arg("SELECT keyword FROM keywords ORDER BY keyword;")
            .output()
            .expect("sqlite3");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    /// Applies a keyword, then runs the same `reset_all` the UI calls, and
    /// proves only Chromify's row is removed. Run explicitly:
    /// `CHROMIFY_CHROME_ROOT=/tmp/chromify-test-profile \
    ///  CHROMIFY_CONFIG_DIR=/tmp/chromify-test-config \
    ///  cargo test live_reset_all_clears_bangs -- --ignored --nocapture`
    #[test]
    #[ignore = "writes to a Chrome Web Data copy and the real policy domain"]
    fn live_reset_all_clears_bangs() {
        assert!(std::env::var_os("CHROMIFY_CHROME_ROOT").is_some());
        bangs::bangs_apply(vec!["yt".to_string()], None).expect("apply bangs");
        let before = keywords();
        eprintln!("before reset_all: {before}");
        assert!(before.contains("!yt"));

        let outcome = reset_all().expect("reset_all");
        let after = keywords();
        eprintln!("after reset_all: {after} (bangs_cleared={})", outcome.bangs_cleared);
        assert!(!after.contains("!yt"));
        assert!(after.contains("google.com"));
    }
}
