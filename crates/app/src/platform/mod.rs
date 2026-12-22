//! ウィンドウとキーの OS 固有の部分。
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_codes;
#[cfg(target_os = "linux")]
pub use linux::{
    after_open, bring_to_front, capture_return_target, holds_input_focus, hotkey_for_layout,
    install_key_monitor, physical_code, prepare_window, return_focus, set_topmost,
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{
    activate_for_dialog, after_dialog, after_open, bring_to_front, capture_return_target,
    forward_accessibility_focus, holds_input_focus, install_key_monitor, physical_code,
    prepare_window, prompt_for_folder, return_focus, set_topmost,
};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{
    after_open, bring_to_front, capture_return_target, composition_canceller, hide_before_close,
    holds_input_focus, install_key_monitor, physical_code, prepare_window, return_focus,
    set_title_bar_dark, set_topmost,
};

/// 保存先の、まだ落としていない iCloud Drive のファイル（`settings_files::is_not_downloaded`）を落とし始める。
/// macOS 13 までは、落としていないファイルを置き換えで置き、読むだけでは落とさないため。落ちたら、見張りか見回りが読む。
/// ほかの OS と macOS 14 からは、置き換えを作らないので何もしない
pub fn download_settings(dir: &std::path::Path) {
    #[cfg(target_os = "macos")]
    macos::download(
        mawok_core::settings_files::not_downloaded_in(dir)
            .into_iter()
            .chain(not_downloaded_history(dir)),
    );
    #[cfg(not(target_os = "macos"))]
    let _ = dir;
}

/// 履歴のフォルダーの、まだ落としていないファイル
#[cfg(target_os = "macos")]
fn not_downloaded_history(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let history = dir.join(mawok_core::history_store::DIR_NAME);
    std::fs::read_dir(&history)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let real = name.strip_prefix('.')?.strip_suffix(".icloud")?;
            Some(history.join(real))
        })
        .filter(|path| mawok_core::settings_files::is_not_downloaded(path))
        .collect()
}
