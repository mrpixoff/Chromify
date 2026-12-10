mod cache;
mod chrome;
mod icon;
mod locale;
mod policies;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ResetOutcome {
    policies: policies::PolicyStatus,
    icon_restored: bool,
}

#[tauri::command]
fn reset_all() -> Result<ResetOutcome, String> {
    let policies = policies::reset_policies()?;
    // Restoring the icon is best-effort: a missing Chrome must not block
    // clearing policies.
    let icon_restored = icon::restore_icon().is_ok();
    Ok(ResetOutcome {
        policies,
        icon_restored,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            chrome::chrome_status,
            chrome::restart_chrome,
            chrome::launch_test_profile,
            icon::preview_icon,
            icon::preview_preset_icon,
            icon::icon_status,
            icon::dock_icons,
            icon::apply_icon,
            icon::restore_icon,
            policies::policies_status,
            policies::set_policy,
            policies::reset_policies,
            cache::cache_status,
            cache::clean_cache,
            reset_all,
            locale::system_locale,
        ])
        .setup(|app| {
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
