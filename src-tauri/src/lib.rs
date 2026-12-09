mod chrome;
mod locale;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            chrome::chrome_status,
            chrome::restart_chrome,
            chrome::launch_test_profile,
            chrome::quit_app,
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
