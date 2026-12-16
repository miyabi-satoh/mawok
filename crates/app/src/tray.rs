//! 設定と問題からトレイメニューを作り、選んだ項目を処理する。
use crate::{
    settings::{ConfigProblem, Settings},
    tray_model::{self, Entry, Problem},
    windows::{self, SettingsCategory},
};
use gpui_kit::{App, Global};
use mawok_core::{draft_keys::Platform, i18n::Lang};

#[derive(Clone, PartialEq, Eq)]
pub struct Model {
    pub entries: Vec<Entry>,
    pub tooltip: String,
    pub shortcut: Option<String>,
}
pub struct Tray(pub std::sync::mpsc::Sender<Model>);
impl Global for Tray {}

pub fn icon(cx: &App) -> Result<(Vec<u8>, u32, u32), String> {
    #[cfg(target_os = "macos")]
    let bytes = include_bytes!("../../../src-tauri/icons/tray-template/36x36.png");
    #[cfg(not(target_os = "macos"))]
    let bytes = include_bytes!("../../../src-tauri/icons/tray/32x32.png");
    let image = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.to_vec())
        .to_image_data(cx.svg_renderer())
        .map_err(|e| e.to_string())?;
    let size = image.size(0);
    let mut rgba = image
        .as_bytes(0)
        .ok_or_else(|| "tray image has no pixels".to_string())?
        .to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok((rgba, size.width.into(), size.height.into()))
}

pub fn model(cx: &App) -> Model {
    let state = cx.global::<Settings>();
    let lang = Lang::resolve(state.config.language, Lang::system());
    let mut problems = Vec::new();
    match state.problems.config {
        Some(ConfigProblem::Unreadable(_)) => problems.push(Problem::SettingsUnreadable),
        Some(ConfigProblem::Unavailable(_)) => problems.push(Problem::Settings),
        None => {}
    }
    if state.problems.hotkey {
        problems.push(Problem::Hotkey);
    }
    if state.problems.autostart {
        problems.push(Problem::Autostart);
    }
    let shortcut = (!state.problems.hotkey && !state.config.hotkey.is_empty())
        .then(|| state.config.hotkey.clone());
    Model {
        entries: tray_model::menu(lang, Platform::current(), &state.config.hotkey, &problems),
        tooltip: tray_model::tooltip(&problems).into(),
        shortcut,
    }
}
pub fn refresh(cx: &mut App) {
    let model = model(cx);
    if let Some(tray) = cx.try_global::<Tray>() {
        let _ = tray.0.send(model.clone());
    }
    #[cfg(any(target_os = "macos", windows))]
    crate::tray_native::refresh(cx, &model);
    cx.global_mut::<crate::hooks::Hooks>().0.update_tray();
}
pub fn dispatch(id: &str, cx: &mut App) {
    match id {
        "show" => crate::draft::tray_toggle(cx),
        "settings" => windows::open_settings(cx, None),
        "manual" => windows::open_manual(cx),
        "quit" => {
            log::info!("exit");
            cx.quit();
        }
        "problem-hotkey" => windows::open_settings(cx, Some(SettingsCategory::Keys)),
        "problem-settings" | "problem-settings-unreadable" | "problem-autostart" => {
            windows::open_settings(cx, Some(SettingsCategory::General))
        }
        _ => {}
    }
}
