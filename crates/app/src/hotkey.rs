//! ホットキーの登録と差し替え。登録の失敗はトレイの問題として残す。
use crate::{
    hooks::Hooks,
    settings::{self, Settings},
};
use gpui_kit::App;
use mawok_core::hotkey::{self, Registrar};

#[cfg(target_os = "linux")]
pub fn uses_portal() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("GDK_BACKEND").map_or(true, |s| !s.starts_with("x11"))
}

struct Adapter<'a>(&'a mut dyn crate::hooks::OsHooks);
impl Registrar for Adapter<'_> {
    fn register(&mut self, key: &str) -> Result<(), String> {
        self.0.register_hotkey(key)
    }
    fn unregister(&mut self, key: &str) -> Result<(), String> {
        self.0.unregister_hotkey(key)
    }
    fn is_registered(&self, key: &str) -> bool {
        self.0.hotkey_registered(key)
    }
}

pub fn initialize(cx: &mut App) {
    let key = cx.global::<Settings>().config.hotkey.clone();
    let registered =
        hotkey::ensure_registered(&mut Adapter(&mut *cx.global_mut::<Hooks>().0), &key);
    cx.global_mut::<Settings>().problems.hotkey = !registered;
    if registered {
        log::info!("hotkey registered: {key}");
    } else {
        log::warn!("couldn't register the hotkey: {key}");
    }
    crate::tray::refresh(cx);
}

/// 外部ファイルで変わったキーを、ファイルを書き直さずに差し替える。
pub fn replace_external(cx: &mut App, current: &str, next: &str) -> Result<(), String> {
    hotkey::replace(
        &mut Adapter(&mut *cx.global_mut::<Hooks>().0),
        current,
        next,
    )?;
    cx.global_mut::<Settings>().problems.hotkey = false;
    log::info!("hotkey registered: {next}");
    Ok(())
}

pub fn change(cx: &mut App, new: &str) -> Result<(), String> {
    let current = cx.global::<Settings>().config.hotkey.clone();
    let result = hotkey::replace(
        &mut Adapter(&mut *cx.global_mut::<Hooks>().0),
        &current,
        new,
    );
    if let Err(error) = result {
        log::warn!("couldn't change the hotkey to {new}: {error}");
        initialize(cx);
        return Err(error);
    }
    if let Err(error) = settings::update(cx, |config| config.hotkey = new.to_owned()) {
        let _ = hotkey::replace(
            &mut Adapter(&mut *cx.global_mut::<Hooks>().0),
            new,
            &current,
        );
        initialize(cx);
        return Err(error);
    }
    initialize(cx);
    Ok(())
}

pub fn pause(cx: &mut App) -> Result<(), String> {
    let key = cx.global::<Settings>().config.hotkey.clone();
    cx.global_mut::<Hooks>().0.unregister_hotkey(&key)
}
pub fn resume(cx: &mut App) {
    initialize(cx);
}
