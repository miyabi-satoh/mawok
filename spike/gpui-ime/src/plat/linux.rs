//! Linux。窓ごとに隠す方法が無いので、出し入れは閉じて作り直すだけ。直前のアプリへのフォーカスはコンポジターに任せる。
//!
//! キーの物理的な位置: GPUI のキーは xkb の配列を通した文字（`keystroke_from_xkb`）で、キーコードを持たない。
//! そこで別の Wayland のつながりで同じ配列（wl_keyboard の keymap）を受け取り、文字からキーの位置を逆に引く。

use std::{os::fd::OwnedFd, sync::Mutex, time::Instant};

use gpui_kit::*;
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum,
    protocol::{wl_keyboard, wl_registry, wl_seat},
};
use xkbcommon::xkb;

use crate::{HideMode, Kind, Opts, log::log, ms};

#[derive(Clone, Copy, Default, Debug)]
pub struct ReturnTarget;

#[derive(Clone, Copy, Debug)]
pub struct Native;

pub fn native_of(_window: &Window) -> Option<Native> {
    Some(Native)
}

pub fn capture_return_target() -> ReturnTarget {
    ReturnTarget
}

pub fn frontmost_app() -> String {
    String::new()
}

pub fn hide(
    handle: AnyWindowHandle,
    _native: Option<Native>,
    _mode: HideMode,
    _return_to: Option<ReturnTarget>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        cx.update(|cx| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        });
    })
    .detach();
}

/// 出ているが前面にない窓を前へ出す。Wayland では、コンポジターが許したときだけ前へ出る
pub fn show(
    handle: AnyWindowHandle,
    _native: Option<Native>,
    _kind: Kind,
    at: Instant,
    cx: &mut App,
) {
    let _ = handle.update(cx, |_, window, _| window.activate_window());
    log!(
        "show: activate_window requested {:.1} ms after toggle",
        ms(at)
    );
}

pub fn after_open(_handle: AnyWindowHandle, _native: Option<Native>, opts: &Opts, _cx: &mut App) {
    if opts.topmost {
        log!("topmost: no API on Linux (Wayland has none; Hyprland can pin by a window rule)");
    }
}

/// デスクトップから受けた xdg-activation のトークン。gpui-fast-linux 0.1.20 は起動したときの環境変数のトークンしか使わず、
/// 実行中に受けたものを窓へ渡す口が無い（`WaylandClientState::startup_activation_token`）。
/// FIX: 手を入れた写し（vendor/gpui-fast-linux）に足した口で、次に開く・前へ出す窓に渡す
pub fn set_activation_token(token: String) {
    log!(
        "activation token received ({} chars); passed to the patched gpui-fast-linux",
        token.len()
    );
    gpui_linux::set_pending_activation_token(token);
}

pub fn rss_text() -> String {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .map(|l| l.trim_start_matches("VmRSS:").trim().to_string())
        })
        .unwrap_or_default()
}

/// evdev のキーコードと、DOM の `KeyboardEvent.code` の名前（mawok の設定ファイルの書き方）
const CODES: &[(u32, &str)] = &[
    (1, "Escape"),
    (2, "Digit1"),
    (3, "Digit2"),
    (4, "Digit3"),
    (5, "Digit4"),
    (6, "Digit5"),
    (7, "Digit6"),
    (8, "Digit7"),
    (9, "Digit8"),
    (10, "Digit9"),
    (11, "Digit0"),
    (12, "Minus"),
    (13, "Equal"),
    (14, "Backspace"),
    (15, "Tab"),
    (16, "KeyQ"),
    (17, "KeyW"),
    (18, "KeyE"),
    (19, "KeyR"),
    (20, "KeyT"),
    (21, "KeyY"),
    (22, "KeyU"),
    (23, "KeyI"),
    (24, "KeyO"),
    (25, "KeyP"),
    (26, "BracketLeft"),
    (27, "BracketRight"),
    (28, "Enter"),
    (30, "KeyA"),
    (31, "KeyS"),
    (32, "KeyD"),
    (33, "KeyF"),
    (34, "KeyG"),
    (35, "KeyH"),
    (36, "KeyJ"),
    (37, "KeyK"),
    (38, "KeyL"),
    (39, "Semicolon"),
    (40, "Quote"),
    (41, "Backquote"),
    (43, "Backslash"),
    (44, "KeyZ"),
    (45, "KeyX"),
    (46, "KeyC"),
    (47, "KeyV"),
    (48, "KeyB"),
    (49, "KeyN"),
    (50, "KeyM"),
    (51, "Comma"),
    (52, "Period"),
    (53, "Slash"),
    (57, "Space"),
    (89, "IntlRo"),
    (92, "Convert"),
    (93, "KanaMode"),
    (94, "NonConvert"),
    (96, "NumpadEnter"),
    (103, "ArrowUp"),
    (105, "ArrowLeft"),
    (106, "ArrowRight"),
    (108, "ArrowDown"),
    (124, "IntlYen"),
];

/// 位置の名前と、その位置で Shift なし・Shift ありで出る文字
static TABLE: Mutex<Vec<(&'static str, String, String)>> = Mutex::new(Vec::new());

/// GPUI のキーの名前（`a`・`,`・`@`・`enter` など）から、今の配列でそれを出す位置を逆に引く
pub fn native_key(keystroke: &Keystroke) -> String {
    let key = keystroke.key.as_str();
    let named = match key {
        "enter" => Some("Enter"),
        "escape" => Some("Escape"),
        "space" => Some("Space"),
        "tab" => Some("Tab"),
        "backspace" => Some("Backspace"),
        "up" => Some("ArrowUp"),
        "down" => Some("ArrowDown"),
        "left" => Some("ArrowLeft"),
        "right" => Some("ArrowRight"),
        _ => None,
    };
    if let Some(name) = named {
        return format!("{name} (by name)");
    }
    let table = TABLE.lock().unwrap();
    if table.is_empty() {
        return "no keymap".into();
    }
    let hits: Vec<String> = table
        .iter()
        .filter_map(|(code, base, shifted)| {
            if base.eq_ignore_ascii_case(key) {
                Some(format!("{code}"))
            } else if shifted == key {
                Some(format!("Shift+{code}"))
            } else {
                None
            }
        })
        .collect();
    if hits.is_empty() {
        "not found".into()
    } else {
        hits.join("|")
    }
}

pub fn install_key_monitor() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        log!("keymap: not on Wayland; physical keys are not looked up");
        return;
    }
    std::thread::spawn(|| {
        let conn = match Connection::connect_to_env() {
            Ok(conn) => conn,
            Err(error) => {
                log!("keymap: could not connect to Wayland: {error}");
                return;
            }
        };
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut state = KeymapState;
        loop {
            if let Err(error) = queue.blocking_dispatch(&mut state) {
                log!("keymap: Wayland connection ended: {error}");
                return;
            }
        }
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
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface == "wl_seat"
        {
            let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(5), qh, ());
            seat.get_keyboard(qh, ());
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
    // SAFETY: コンポジターが渡した keymap の fd と大きさ
    let keymap = match unsafe {
        xkb::Keymap::new_from_fd(
            &context,
            fd,
            size,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
    } {
        Ok(Some(keymap)) => keymap,
        other => {
            log!("keymap: could not read: {:?}", other.err());
            return;
        }
    };
    let char_at = |code: u32, level: u32| -> String {
        keymap
            .key_get_syms_by_level((code + 8).into(), 0, level)
            .first()
            .map(|sym| xkb::keysym_to_utf8(*sym).trim_end_matches('\0').to_string())
            .unwrap_or_default()
    };
    let table: Vec<_> = CODES
        .iter()
        .map(|(code, name)| (*name, char_at(*code, 0), char_at(*code, 1)))
        .collect();
    let layouts: Vec<String> = (0..keymap.num_layouts())
        .map(|i| keymap.layout_get_name(i).to_string())
        .collect();
    let sample: Vec<String> = table
        .iter()
        .filter(|(name, ..)| {
            [
                "BracketLeft",
                "Equal",
                "Quote",
                "Semicolon",
                "IntlYen",
                "IntlRo",
                "Digit2",
            ]
            .contains(name)
        })
        .map(|(name, base, shifted)| format!("{name}={base:?}/{shifted:?}"))
        .collect();
    log!("keymap: layouts={layouts:?} sample: {}", sample.join(" "));
    *TABLE.lock().unwrap() = table;
}

/// glibc 2.43 の Linux（Ubuntu 26.04 の VM）で動かすための作り。Arch の glibc 2.44 で作ると、cosh・sinh が
/// GLIBC_2.44 の版を指して、古い glibc では起動しない。実行ファイルの中に定義を置いて、版のついた参照を作らせない
#[cfg(feature = "glibc-2-43")]
#[unsafe(no_mangle)]
pub extern "C" fn cosh(x: f64) -> f64 {
    (x.exp() + (-x).exp()) / 2.0
}

#[cfg(feature = "glibc-2-43")]
#[unsafe(no_mangle)]
pub extern "C" fn sinh(x: f64) -> f64 {
    (x.exp() - (-x).exp()) / 2.0
}
