//! macOS と Windows のトレイと OS メニュー。
use crate::{Command, tray::Model, tray_model::Entry};
use gpui_kit::{App, Global, base::async_util::Sender};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

pub struct NativeTray(TrayIcon);
impl Global for NativeTray {}

fn menu(model: &Model) -> Result<Menu, String> {
    let menu = Menu::new();
    for entry in &model.entries {
        match entry {
            Entry::Separator => menu.append(&PredefinedMenuItem::separator()),
            Entry::Item(item) => {
                let accelerator = (item.id == "show")
                    .then_some(model.shortcut.as_deref())
                    .flatten()
                    .and_then(|value| value.parse().ok());
                menu.append(&MenuItem::with_id(item.id, &item.label, true, accelerator))
            }
        }
        .map_err(|error| error.to_string())?;
    }
    Ok(menu)
}

pub fn start(cx: &mut App, model: &Model, commands: Sender<Command>) -> Result<(), String> {
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        let _ = commands.send_blocking(Command::Tray(event.id.as_ref().into()));
    })));
    let (pixels, width, height) = crate::tray::icon(cx)?;
    let icon = Icon::from_rgba(pixels, width, height).map_err(|e| e.to_string())?;
    let builder = TrayIconBuilder::new();
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(icon);
    #[cfg(windows)]
    let builder = builder.with_icon(icon);
    let icon = builder
        .with_menu(Box::new(menu(model)?))
        .with_tooltip(&model.tooltip)
        .with_menu_on_left_click(true)
        .build()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    if let Some(status) = icon.ns_status_item() {
        let tray = icon.clone();
        crate::tray_press::on_press(&status, move || {
            if let Some(main) = objc2::MainThreadMarker::new() {
                let app = objc2_app_kit::NSApplication::sharedApplication(main);
                if !app.isActive() {
                    #[allow(deprecated)]
                    app.activateIgnoringOtherApps(true);
                }
            }
            tray.show_menu();
        });
    }
    cx.set_global(NativeTray(icon));
    Ok(())
}
/// アイコンを外す。外さずに終わると、利用者がポインターを重ねるまで、押せないアイコンが残る
#[cfg(windows)]
pub fn remove(cx: &mut App) {
    if cx.has_global::<NativeTray>() {
        drop(cx.remove_global::<NativeTray>());
    }
}
pub fn refresh(cx: &mut App, model: &Model) {
    // トレイが無いとき（UI テスト）はメニューを作らない。muda のメニューはメインスレッドでしか作れず、テストのスレッドで落ちる
    let Some(tray) = cx.try_global::<NativeTray>() else {
        return;
    };
    if let Ok(menu) = menu(model) {
        tray.0.set_menu(Some(Box::new(menu)));
        if let Err(error) = tray.0.set_tooltip(Some(&model.tooltip)) {
            log::warn!("couldn't update tray tooltip: {error}");
        }
    }
}
