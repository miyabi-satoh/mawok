//! Wayland のキーマップから、GPUI のキーに対応する物理位置を引く。
use super::linux_codes::CODES;
use gpui_kit::Keystroke;
use std::{os::fd::OwnedFd, sync::Mutex};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum,
    protocol::{wl_keyboard, wl_registry, wl_seat},
};
use xkbcommon::xkb;

pub fn after_open(_: &gpui_kit::Window, _: bool, _: bool, _: &mut gpui_kit::App) {}
pub fn bring_to_front(window: &mut gpui_kit::Window, _: &mut gpui_kit::App) {
    window.activate_window();
}
pub fn capture_return_target() -> isize {
    0
}
pub fn return_focus(_: isize) {}

static TABLE: Mutex<Vec<(&'static str, String, String)>> = Mutex::new(Vec::new());

/// 同じ文字を出すキーが複数ある場合は位置を決めつけない。
pub fn physical_code(key: &Keystroke) -> Option<&'static str> {
    let table = TABLE.lock().ok()?;
    let mut matches = table
        .iter()
        .filter(|(_, base, shifted)| {
            let value = if key.modifiers.shift { shifted } else { base };
            !value.is_empty() && value.eq_ignore_ascii_case(&key.key)
        })
        .map(|(code, _, _)| *code);
    let found = matches.next()?;
    if matches.next().is_some() {
        None
    } else {
        Some(found)
    }
}

pub fn install_key_monitor() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none()
        || std::env::var("GDK_BACKEND").is_ok_and(|value| value == "x11")
    {
        log::warn!("X11 keymap lookup is unavailable; using the US key fallback");
        return;
    }
    std::thread::spawn(|| {
        let Ok(connection) = Connection::connect_to_env() else {
            return;
        };
        let mut queue = connection.new_event_queue();
        let handle = queue.handle();
        connection.display().get_registry(&handle, ());
        let mut state = KeymapState;
        while queue.blocking_dispatch(&mut state).is_ok() {}
    });
}

struct KeymapState;
impl Dispatch<wl_registry::WlRegistry, ()> for KeymapState {
    fn event(
        _: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface == "wl_seat"
        {
            registry
                .bind::<wl_seat::WlSeat, _, _>(name, version.min(5), handle, ())
                .get_keyboard(handle, ());
        }
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for KeymapState {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_keyboard::WlKeyboard, ()> for KeymapState {
    fn event(
        _: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Keymap { format, fd, size } = event
            && format == WEnum::Value(wl_keyboard::KeymapFormat::XkbV1)
        {
            load_keymap(fd, size as usize);
        }
    }
}
fn load_keymap(fd: OwnedFd, size: usize) {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    // SAFETY: compositor が渡す keymap のファイルと長さ。
    let Ok(Some(keymap)) = (unsafe {
        xkb::Keymap::new_from_fd(
            &context,
            fd,
            size,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
    }) else {
        return;
    };
    let char_at = |code: u32, level: u32| {
        keymap
            .key_get_syms_by_level((code + 8).into(), 0, level)
            .first()
            .map(|sym| xkb::keysym_to_utf8(*sym).trim_end_matches('\0').to_owned())
            .unwrap_or_default()
    };
    if let Ok(mut table) = TABLE.lock() {
        *table = CODES
            .iter()
            .map(|(code, name)| (*name, char_at(*code, 0), char_at(*code, 1)))
            .collect();
    }
}
