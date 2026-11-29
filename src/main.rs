// No console on Windows when built in release mode.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = sticky_notes::run() {
        sticky_notes::logging::error(&format!("Could not open the window: {error}"));
        std::process::exit(1);
    }
}
