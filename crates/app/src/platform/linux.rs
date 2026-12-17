//! デスクトップのキーマップから、GPUI のキーに対応する物理位置を引く。
use super::linux_codes::CODES;
use gpui_kit::Keystroke;
use std::{os::fd::OwnedFd, sync::Mutex};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum,
    protocol::{wl_keyboard, wl_registry, wl_seat},
};
use xkbcommon::xkb;

pub fn after_open(window: &gpui_kit::Window, topmost: bool, _: bool, cx: &mut gpui_kit::App) {
    set_topmost(window, topmost, cx);
}

/// 「常に最前面に表示」。X11 では窓に `_NET_WM_STATE_ABOVE` を付け外しする（EWMH。Tauri 版の GTK の keep_above と同じ指定）。
/// FIX: Wayland では反映しない。窓を最前面に保つ口が Wayland に無く（Tauri 版でも効かない）、GPUI もこの指定を出さないため
pub fn set_topmost(window: &gpui_kit::Window, enabled: bool, _: &mut gpui_kit::App) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Xcb(handle) = handle.as_raw() else {
        return;
    };
    if let Err(error) = set_x11_above(handle.window.get(), enabled) {
        log::warn!("couldn't set always on top on X11: {error}");
    }
}

/// GPUI の XCB のつながりとは別につなぐ（窓の ID は X サーバーの上で共通なので、どのつながりからでも指せる）。
/// 出した後の窓は、ウィンドウマネージャーへの依頼（ルートの窓への ClientMessage）で変える。出す前の窓は依頼を受け付けないので、
/// 窓の `_NET_WM_STATE` を書き、出すときにウィンドウマネージャーに読ませる（EWMH の `_NET_WM_STATE`）
fn set_x11_above(window: u32, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{
            AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState, PropMode,
        },
        wrapper::ConnectionExt as _,
    };
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let state = connection
        .intern_atom(false, b"_NET_WM_STATE")?
        .reply()?
        .atom;
    let above = connection
        .intern_atom(false, b"_NET_WM_STATE_ABOVE")?
        .reply()?
        .atom;
    let mapped = connection.get_window_attributes(window)?.reply()?.map_state != MapState::UNMAPPED;
    if mapped {
        // data: 1 が付ける・0 が外す、変える状態、2つ目の状態（無し）、依頼元はふつうのアプリ（1）
        let event =
            ClientMessageEvent::new(32, window, state, [u32::from(enabled), above, 0, 1, 0]);
        connection.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )?;
    } else {
        let current = connection
            .get_property(false, window, state, AtomEnum::ATOM, 0, 64)?
            .reply()?;
        let mut next: Vec<u32> = current
            .value32()
            .into_iter()
            .flatten()
            .filter(|atom| *atom != above)
            .collect();
        if enabled {
            next.push(above);
        }
        connection.change_property32(PropMode::REPLACE, window, state, AtomEnum::ATOM, &next)?;
    }
    connection.flush()?;
    Ok(())
}
/// 設定・使い方・第三者のソフトウェアの窓。Linux では位置も大きさも戻さず、毎回既定の大きさで開く（docs/platform.md「Linux のそのほか」）
pub fn prepare_window(_: &gpui_kit::Window, _: &str, _: &mut gpui_kit::App) {}
pub fn bring_to_front(window: &mut gpui_kit::Window, _: &mut gpui_kit::App) {
    window.activate_window();
}
pub fn capture_return_target() -> isize {
    0
}
pub fn return_focus(_: isize) {}

static TABLE: Mutex<Vec<(&'static str, String, String)>> = Mutex::new(Vec::new());

/// 同じ文字を出すキーが別の位置にもある場合は位置を決めつけない。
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
    if matches.any(|code| code != found) {
        None
    } else {
        Some(found)
    }
}

pub fn install_key_monitor() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none()
        || std::env::var("GDK_BACKEND").is_ok_and(|value| value.starts_with("x11"))
    {
        std::thread::spawn(load_x11_keymap);
        return;
    }
    std::thread::spawn(|| {
        let Ok(connection) = Connection::connect_to_env() else {
            return;
        };
        let mut queue = connection.new_event_queue();
        let handle = queue.handle();
        connection.display().get_registry(&handle, ());
        let mut state = KeymapState { keyboard: false };
        while queue.blocking_dispatch(&mut state).is_ok() {}
    });
}

struct KeymapState {
    /// キーボードをもう受け取っているか。seat の知らせが重ねて来ても、二重に受け取らない
    keyboard: bool,
}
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
            registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(5), handle, ());
        }
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for KeymapState {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        // キーボードのない seat にキーボードを求めるのはプロトコルの違反なので、あると知らされてから受け取る
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
            && capabilities.contains(wl_seat::Capability::Keyboard)
            && !state.keyboard
        {
            state.keyboard = true;
            seat.get_keyboard(handle, ());
        }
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
    // この接続は窓を持たず、今どの配列かの知らせ（wl_keyboard の modifiers）を受けない。すべての配列を表に入れ、
    // 配列によって同じ文字が別の位置にあるときは、位置を決めつけない
    set_keymap(&keymap, 0..keymap.num_layouts());
}

fn load_x11_keymap() {
    use x11rb::{
        connection::Connection as _,
        protocol::{
            Event,
            xkb::{self as x11kb, ConnectionExt as _},
        },
    };
    let Ok((connection, _)) = x11rb::xcb_ffi::XCBConnection::connect(None) else {
        log::warn!("couldn't connect to X11 for the keymap");
        return;
    };
    let mut major = 0;
    let mut minor = 0;
    let mut event = 0;
    let mut error = 0;
    if !xkb::x11::setup_xkb_extension(
        &connection,
        xkb::x11::MIN_MAJOR_XKB_VERSION,
        xkb::x11::MIN_MINOR_XKB_VERSION,
        xkb::x11::SetupXkbExtensionFlags::NoFlags,
        &mut major,
        &mut minor,
        &mut event,
        &mut error,
    ) {
        log::warn!("couldn't initialize the X11 keyboard extension");
        return;
    }
    let id = xkb::x11::get_core_keyboard_device_id(&connection);
    if id < 0 {
        log::warn!("couldn't find the X11 keyboard");
        return;
    }
    let events = x11kb::EventType::STATE_NOTIFY
        | x11kb::EventType::MAP_NOTIFY
        | x11kb::EventType::NEW_KEYBOARD_NOTIFY;
    let parts = x11kb::MapPart::KEY_TYPES
        | x11kb::MapPart::KEY_SYMS
        | x11kb::MapPart::MODIFIER_MAP
        | x11kb::MapPart::EXPLICIT_COMPONENTS
        | x11kb::MapPart::KEY_ACTIONS
        | x11kb::MapPart::KEY_BEHAVIORS
        | x11kb::MapPart::VIRTUAL_MODS
        | x11kb::MapPart::VIRTUAL_MOD_MAP;
    let watched = connection
        .xkb_select_events(
            x11kb::ID::USE_CORE_KBD.into(),
            0u8.into(),
            events,
            parts,
            parts,
            &x11kb::SelectEventsAux::new(),
        )
        .map_err(|e| e.to_string())
        .and_then(|cookie| cookie.check().map_err(|e| e.to_string()));
    if let Err(error) = watched {
        log::warn!("couldn't watch X11 keymap changes: {error}");
    }
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let update = || {
        let keymap = xkb::x11::keymap_new_from_device(
            &context,
            &connection,
            id,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        );
        let state = xkb::x11::state_new_from_device(&keymap, &connection, id);
        let layout = state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);
        set_keymap(&keymap, layout..layout + 1);
    };
    update();
    while let Ok(event) = connection.wait_for_event() {
        match event {
            Event::XkbMapNotify(_) | Event::XkbNewKeyboardNotify(_) => update(),
            Event::XkbStateNotify(state)
                if u16::from(state.changed) & u16::from(x11kb::StatePart::GROUP_STATE) != 0 =>
            {
                update()
            }
            _ => {}
        }
    }
}

fn set_keymap(keymap: &xkb::Keymap, layouts: std::ops::Range<u32>) {
    let char_at = |code: u32, layout: u32, level: u32| {
        keymap
            .key_get_syms_by_level((code + 8).into(), layout, level)
            .first()
            .map(|sym| xkb::keysym_to_utf8(*sym).trim_end_matches('\0').to_owned())
            .unwrap_or_default()
    };
    let char_at = &char_at;
    if let Ok(mut table) = TABLE.lock() {
        *table = layouts
            .flat_map(|layout| {
                CODES.iter().map(move |(code, name)| {
                    (*name, char_at(*code, layout, 0), char_at(*code, layout, 1))
                })
            })
            .collect();
    }
}
