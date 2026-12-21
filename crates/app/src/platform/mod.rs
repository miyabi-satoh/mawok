//! ウィンドウとキーの OS 固有の部分。
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_codes;
#[cfg(target_os = "linux")]
pub use linux::{
    after_open, bring_to_front, capture_return_target, holds_input_focus, install_key_monitor,
    physical_code, prepare_window, return_focus, set_topmost,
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
