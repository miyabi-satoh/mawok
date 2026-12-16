//! Mawok の、窓や画面の枠組みに触れないロジック。Tauri 版（src-tauri）と GPUI 版が同じものを使う
//! （移行の間も Tauri 版を出せ、ロジックの直しが二重にならないため）。

pub mod atomic_file;
pub mod backup;
pub mod backup_restore;
pub mod config;
pub mod debounce;
pub mod device;
pub mod draft_file;
pub mod draft_keys;
pub mod draft_window;
pub mod error_codes;
pub mod folder_access;
pub mod hex;
pub mod history_store;
pub mod hotkey;
pub mod i18n;
pub mod launch;
pub mod messages;
#[cfg(windows)]
pub mod package;
pub mod placement;
#[cfg(target_os = "linux")]
pub mod portal_hotkey;
pub mod profile;
pub mod settings_files;
pub mod settings_watch;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod text;
#[cfg(target_os = "linux")]
pub mod toggle;
pub mod ui;
