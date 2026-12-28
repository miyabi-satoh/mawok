//! ウィンドウとキーの OS 固有の部分。
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_codes;
#[cfg(target_os = "linux")]
pub use linux::{
    after_open, bring_to_front, capture_return_target, holds_input_focus, hotkey_for_layout,
    install_key_monitor, monospace_font, physical_code, prepare_window, return_focus, set_topmost,
    shift_pressed,
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{
    activate_for_dialog, after_dialog, after_open, bring_to_front, capture_return_target,
    forward_accessibility_focus, holds_input_focus, install_key_monitor, monospace_font,
    physical_code, prepare_window, prompt_for_folder, return_focus, set_topmost, shift_pressed,
    since_last_leaving_press,
};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{
    after_open, bring_to_front, capture_return_target, composition_canceller, display_of,
    hide_before_close, holds_input_focus, install_key_monitor, monospace_font, physical_code,
    prepare_window, return_focus, set_title_bar_dark, set_topmost, shift_pressed,
};

/// OS のキーの番号（`code`）を、キーの位置の名前にする
#[cfg(any(target_os = "macos", windows))]
fn code_name(codes: &[(u32, &'static str)], code: u32) -> Option<&'static str> {
    codes
        .iter()
        .find_map(|(value, name)| (*value == code).then_some(*name))
}

/// 保存先の、まだ落としていない iCloud Drive のファイル（`settings_files::is_not_downloaded`）を落とし始める。
/// macOS 13 までは、落としていないファイルを置き換えで置き、読むだけでは落とさないため。落ちたら、見張りか見回りが読む。
/// ほかの OS と macOS 14 からは、置き換えを作らないので何もしない
pub fn download_settings(dir: &std::path::Path) {
    #[cfg(target_os = "macos")]
    macos::download(
        mawok_core::settings_files::not_downloaded_in(dir)
            .into_iter()
            .chain(mawok_core::history_store::not_downloaded_in(dir)),
    );
    #[cfg(not(target_os = "macos"))]
    let _ = dir;
}
