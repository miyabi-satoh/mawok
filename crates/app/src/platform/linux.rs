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

/// X11 の窓の ID。Wayland の窓なら None
fn x11_window(window: &gpui_kit::Window) -> Option<u32> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

/// 「常に最前面に表示」。X11 では窓に `_NET_WM_STATE_ABOVE` を付け外しする（EWMH）。
/// FIX: Wayland では反映しない。窓を最前面に保つ口が Wayland に無く、GPUI もこの指定を出さないため
pub fn set_topmost(window: &gpui_kit::Window, enabled: bool, _: &mut gpui_kit::App) {
    let Some(id) = x11_window(window) else {
        return;
    };
    if let Err(error) = set_x11_above(id, enabled) {
        log::warn!("couldn't set always on top on X11: {error}");
    }
}

/// GPUI の XCB のつながりとは別につなぐ（窓の ID は X サーバーの上で共通なので、どのつながりからでも指せる）。
/// ウィンドウマネージャーが管理している窓は、ルートの窓へのクライアントメッセージで変え、管理する前の窓は、窓の `_NET_WM_STATE` を書いて
/// 管理を始めるときに読ませる（EWMH の `_NET_WM_STATE`）。GPUI が窓を出す（MapWindow）のとウィンドウマネージャーが管理を始めるのは
/// 非同期で、その間に送ったメッセージは捨てられ、書いた属性も管理を始めたときに上書きされることがある（GNOME 46 の Xorg で起きた）。
/// そこで属性を書いた上で、別のスレッドでメッセージを送り、反映されるまで送り直す
fn set_x11_above(window: u32, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, PropMode},
        wrapper::ConnectionExt as _,
    };
    let (connection, _) = x11rb::connect(None)?;
    let atoms = X11Atoms::new(&connection)?;
    let mut next: Vec<u32> = x11_states(&connection, window, &atoms)?
        .into_iter()
        .filter(|atom| *atom != atoms.above)
        .collect();
    if enabled {
        next.push(atoms.above);
    }
    connection.change_property32(
        PropMode::REPLACE,
        window,
        atoms.state,
        AtomEnum::ATOM,
        &next,
    )?;
    connection.flush()?;
    // 送り直している間に次の指定が来たら、前の指定の送り直しをやめる（続けて切り替えると、前の指定が後から当たるため）
    let turn = {
        let mut turns = X11_ABOVE_TURNS.lock().unwrap_or_else(|e| e.into_inner());
        let turn = turns.entry(window).or_insert(0);
        *turn += 1;
        *turn
    };
    std::thread::spawn(move || {
        if let Err(error) = request_x11_above(window, enabled, turn) {
            log::warn!("couldn't set always on top on X11: {error}");
        }
    });
    Ok(())
}

/// 窓ごとの、「常に最前面に表示」の指定の通し番号
static X11_ABOVE_TURNS: Mutex<std::collections::BTreeMap<u32, u64>> =
    Mutex::new(std::collections::BTreeMap::new());

fn is_latest_x11_above(window: u32, turn: u64) -> bool {
    X11_ABOVE_TURNS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&window)
        == Some(&turn)
}

struct X11Atoms {
    wm_state: u32,
    state: u32,
    above: u32,
}

impl X11Atoms {
    fn new(
        connection: &impl x11rb::connection::Connection,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        use x11rb::protocol::xproto::ConnectionExt as _;
        let intern = |name: &[u8]| -> Result<u32, Box<dyn std::error::Error>> {
            Ok(connection.intern_atom(false, name)?.reply()?.atom)
        };
        Ok(Self {
            wm_state: intern(b"WM_STATE")?,
            state: intern(b"_NET_WM_STATE")?,
            above: intern(b"_NET_WM_STATE_ABOVE")?,
        })
    }
}

fn x11_states(
    connection: &impl x11rb::connection::Connection,
    window: u32,
    atoms: &X11Atoms,
) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
    let reply = connection
        .get_property(false, window, atoms.state, AtomEnum::ATOM, 0, 64)?
        .reply()?;
    Ok(reply.value32().into_iter().flatten().collect())
}

/// 窓が管理されて（`WM_STATE` が付き）見えるようになったら `_NET_WM_STATE_ABOVE` の付け外しを依頼し、反映されるまで2秒まで送り直す。
/// GNOME の Xorg は、管理を始めてから枠を付けて見せるまでの間に届いた依頼を捨てる
fn request_x11_above(
    window: u32,
    enabled: bool,
    turn: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState},
    };
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let atoms = X11Atoms::new(&connection)?;
    for _ in 0..20 {
        if !is_latest_x11_above(window, turn) {
            return Ok(());
        }
        // 待つ間に窓を閉じた（隠した）ら、やめる
        let (Ok(property), Ok(attributes)) = (
            connection
                .get_property(false, window, atoms.wm_state, AtomEnum::ANY, 0, 2)?
                .reply(),
            connection.get_window_attributes(window)?.reply(),
        ) else {
            return Ok(());
        };
        let managed = property.value_len > 0;
        let viewable = attributes.map_state == MapState::VIEWABLE;
        if managed && viewable {
            // data: 1 が付ける・0 が外す、変える状態、2つ目の状態（無し）、依頼元はふつうのアプリ（1）
            let event = ClientMessageEvent::new(
                32,
                window,
                atoms.state,
                [u32::from(enabled), atoms.above, 0, 1, 0],
            );
            connection.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )?;
            connection.flush()?;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        if !is_latest_x11_above(window, turn) {
            return Ok(());
        }
        if managed
            && viewable
            && x11_states(&connection, window, &atoms)?.contains(&atoms.above) == enabled
        {
            return Ok(());
        }
    }
    Err("the window manager didn't apply the request".into())
}

/// X11 で、窓が X の入力フォーカスを持っているか（Wayland では false）。
/// FIX: gpui-fast-linux は、キーボードの掴み（grab）で届く FocusOut（mode が Grab）でも窓を非アクティブにする。
/// ホットキー（Mawok の XGrabKey もデスクトップのキー設定も）を押すと掴みが始まり、押している間は前面の窓でも
/// `is_window_active` が false になるので、出ている窓をホットキーで隠せない。掴みの間も入力フォーカスは変わらないので、それを読む
pub fn holds_input_focus(window: &gpui_kit::Window) -> bool {
    let Some(id) = x11_window(window) else {
        return false;
    };
    match x11_input_focus() {
        Ok(focus) => focus == id,
        Err(error) => {
            log::warn!("couldn't read the X11 input focus: {error}");
            false
        }
    }
}

fn x11_input_focus() -> Result<u32, Box<dyn std::error::Error>> {
    use x11rb::protocol::xproto::ConnectionExt as _;
    let (connection, _) = x11rb::connect(None)?;
    Ok(connection.get_input_focus()?.reply()?.focus)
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
/// 表に無ければ None。いくつもの位置で打てる文字で、位置を決められなければ空にする（日本語配列の ¥ と ろ の「\」など）。
/// 空の位置は、記録で「使えません」と断る。US 配列の位置で決めると、別のキーを割り当てたことになる
pub fn physical_code(key: &Keystroke, shift: bool) -> Option<&'static str> {
    code_in(&TABLE.lock().ok()?, &key.key, shift)
}

fn code_in(
    table: &[(&'static str, String, String)],
    key: &str,
    shift: bool,
) -> Option<&'static str> {
    let codes: Vec<&'static str> = table
        .iter()
        .filter(|(_, base, shifted)| {
            let value = if shift { shifted } else { base };
            !value.is_empty() && value.eq_ignore_ascii_case(key)
        })
        .map(|(code, _, _)| *code)
        .collect();
    let first = *codes.first()?;
    if codes.iter().all(|code| *code == first) {
        return Some(first);
    }
    // Enter とテンキーの Enter のように同じ名前のキーは、US 配列と同じ位置のほうにする
    let usual = crate::keys::fallback_code(key);
    Some(
        codes
            .into_iter()
            .find(|code| usual.as_deref() == Some(*code))
            .unwrap_or_default(),
    )
}

/// 今受けているキーを、Shift を押しながら打ったか
pub fn shift_pressed(window: &gpui_kit::Window) -> bool {
    window.modifiers().shift
}

/// 等幅の総称（monospace）で使う書体。デスクトップで決めてある書体を fontconfig に聞き、聞けなければ DejaVu Sans Mono にする。
/// 決め打ちにすると、その書体を入れていないディストリビューションで、等幅でない書体になる
pub fn monospace_font() -> &'static str {
    static FAMILY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FAMILY.get_or_init(|| {
        std::process::Command::new("fc-match")
            .args(["--format=%{family[0]}", "monospace"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|family| family.trim().to_owned())
            .filter(|family| !family.is_empty())
            .unwrap_or_else(|| {
                log::warn!("couldn't ask fontconfig for the monospace font");
                "DejaVu Sans Mono".into()
            })
    })
}

pub fn install_key_monitor() {
    // Wayland の窓なら portal のホットキーを使う（hotkey.rs）。それ以外は X11 の窓
    if !crate::hotkey::uses_portal() {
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

/// 登録に渡すホットキーを、X11 の今のキー配列に合わせて書き換える（`mawok_core::hotkey::for_x11_layout`）。
/// X に繋がらなければ、そのまま渡す
pub fn hotkey_for_layout(hotkey: &str) -> Option<String> {
    use x11rb::{connection::Connection as _, protocol::xproto::ConnectionExt as _};
    let mapping = (|| -> Result<_, Box<dyn std::error::Error>> {
        let (connection, _) = x11rb::connect(None)?;
        let setup = connection.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let reply = connection
            .get_keyboard_mapping(min, max - min + 1)?
            .reply()?;
        Ok((min, reply))
    })();
    let (min, reply) = match mapping {
        Ok(mapping) => mapping,
        Err(error) => {
            log::warn!("couldn't read the X keyboard mapping: {error}");
            return Some(hotkey.to_string());
        }
    };
    let per_keycode = usize::from(reply.keysyms_per_keycode).max(1);
    mawok_core::hotkey::for_x11_layout(
        hotkey,
        |name| {
            CODES
                .iter()
                .find_map(|(code, code_name)| (*code_name == name).then_some(code + 8))
        },
        |keysym| {
            reply
                .keysyms
                .chunks(per_keycode)
                .position(|keysyms| keysyms.contains(&keysym))
                .map(|index| u32::from(min) + index as u32)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_on_several_keys_has_no_position() {
        // 日本語配列の一部。¥ と ろ は、どちらも「\\」を打つ
        let table: Vec<_> = [
            ("Digit2", "2", "\""),
            ("IntlYen", "\\", "|"),
            ("IntlRo", "\\", "_"),
            ("Enter", "enter", "enter"),
            ("NumpadEnter", "enter", "enter"),
        ]
        .map(|(code, base, shifted)| (code, base.to_owned(), shifted.to_owned()))
        .into();
        for (key, shift, expected) in [
            ("2", false, Some("Digit2")),
            ("\"", true, Some("Digit2")),
            // 位置を決められないキーは、US 配列の Backslash にしない
            ("\\", false, Some("")),
            ("|", true, Some("IntlYen")),
            // 同じ名前のキーは、US 配列と同じ位置のほう
            ("enter", false, Some("Enter")),
            // 表に無い
            ("f1", false, None),
        ] {
            assert_eq!(code_in(&table, key, shift), expected, "{key} {shift}");
        }
    }
}
