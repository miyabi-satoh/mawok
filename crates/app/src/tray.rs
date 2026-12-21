//! 設定と問題からトレイメニューを作り、選んだ項目を処理する。
use crate::{
    settings::{ConfigProblem, Settings},
    tray_model::{self, Entry, Problem},
    windows::{self, SettingsCategory},
};
use gpui_kit::{App, Global};
use mawok_core::draft_keys::Platform;

#[derive(Clone, PartialEq, Eq)]
pub struct Model {
    pub entries: Vec<Entry>,
    pub tooltip: String,
    pub shortcut: Option<String>,
}
pub struct Tray(pub std::sync::mpsc::Sender<Model>);
impl Global for Tray {}

/// 今トレイに出しているもの
#[derive(Default)]
pub struct Shown(Option<Model>);
impl Global for Shown {}

pub fn icon(cx: &App) -> Result<(Vec<u8>, u32, u32), String> {
    #[cfg(target_os = "macos")]
    let bytes = include_bytes!("../assets/tray-template.png");
    #[cfg(not(target_os = "macos"))]
    let bytes = include_bytes!("../assets/tray.png");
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
    let lang = state.lang();
    let mut problems = Vec::new();
    match state.problems.config {
        Some(ConfigProblem::Unreadable(_) | ConfigProblem::NotRead(_)) => {
            problems.push(Problem::SettingsUnreadable)
        }
        Some(ConfigProblem::Unavailable(_)) => problems.push(Problem::Settings),
        None => {}
    }
    if state.problems.hotkey {
        problems.push(Problem::Hotkey);
    }
    if state.problems.autostart.is_some() {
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

/// トレイを作るときの内容。以後の `refresh` は、これと比べる
pub fn first(cx: &mut App) -> Model {
    let model = model(cx);
    cx.default_global::<Shown>().0 = Some(model.clone());
    model
}

/// 設定と問題をトレイに反映する。出しているものと同じなら何もしない。
/// Windows はメニューを作り直すと、開いているメニューが消えるため
pub fn refresh(cx: &mut App) {
    let model = model(cx);
    let shown = &mut cx.default_global::<Shown>().0;
    if shown.as_ref() == Some(&model) {
        return;
    }
    *shown = Some(model.clone());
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
        "quit" => windows::quit(cx),
        "problem-hotkey" => windows::open_settings(cx, Some(SettingsCategory::Keys)),
        "problem-settings" | "problem-settings-unreadable" | "problem-autostart" => {
            windows::open_settings(cx, Some(SettingsCategory::General))
        }
        _ => {}
    }
}
