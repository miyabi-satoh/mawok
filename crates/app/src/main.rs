// リリースの版では、Windows でコンソールの窓を開かない（src-tauri の main.rs と同じ）。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    mawok_app::run();
}
