//! 後のフェーズで作るウィンドウの入口。
use gpui_kit::App;
#[derive(Debug, Clone, Copy)]
pub enum SettingsCategory {
    General,
    Keys,
}
pub fn open_settings(_: &mut App, category: Option<SettingsCategory>) {
    log::info!("open settings requested: {category:?}");
}
pub fn open_manual(_: &mut App) {
    log::info!("open manual requested");
}
