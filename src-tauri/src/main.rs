#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|argument| argument == "--check-sync") {
        chromify_lib::check_sync_cli();
        return;
    }
    chromify_lib::run();
}
