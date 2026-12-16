//! macOS。OS の非表示は NSWindow の orderOut、直前のアプリへのフォーカスは NSApplication の hide（今の mawok の focus.rs と同じ）。
//! キーの物理的な位置は、GPUI より先に NSEvent のローカルモニターで keyCode を控えて読む。

use std::{
    ptr::NonNull,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use gpui_kit::*;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSEvent, NSEventMask, NSView, NSWindow, NSWindowCollectionBehavior, NSWorkspace,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{HideMode, Kind, Opts, log::log, ms};

#[derive(Clone, Copy, Default, Debug)]
pub struct ReturnTarget;

/// 窓の NSView
#[derive(Clone, Copy, Debug)]
pub struct Native(usize);

pub fn native_of(window: &Window) -> Option<Native> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(handle) => Some(Native(handle.ns_view.as_ptr() as usize)),
        _ => None,
    }
}

fn ns_window(native: Native) -> Option<Retained<NSWindow>> {
    // SAFETY: GPUI が作った窓の NSView。窓が生きている間だけ呼ぶ
    let view: &NSView = unsafe { &*(native.0 as *const NSView) };
    view.window()
}

/// 戻り先は控えない。NSApplication の hide が直前のアプリをアクティブにする
pub fn capture_return_target() -> ReturnTarget {
    ReturnTarget
}

pub fn frontmost_app() -> String {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.localizedName())
        .map(|name| name.to_string())
        .unwrap_or_default()
}

/// FIX: orderOut・remove_window は、その場で GPUI の受け口（窓のキーが外れた知らせ）を呼び、App を借りる。
/// App を借りている間に呼ぶと二重に借りるので、`cx.spawn` の中で呼ぶ（haruka の hide_windows.rs と同じ）
pub fn hide(
    handle: AnyWindowHandle,
    native: Option<Native>,
    mode: HideMode,
    return_to: Option<ReturnTarget>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        match (mode, native.and_then(ns_window)) {
            (HideMode::Os, Some(window)) => window.orderOut(None),
            _ => {
                cx.update(|cx| {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                });
            }
        }
        if return_to.is_some() {
            cx.update(|cx| cx.hide());
        }
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        log!("hide: frontmost 200 ms later = {}", frontmost_app());
    })
    .detach();
}

/// 隠した窓、または後ろに回った窓を前へ出してキーを入れる
pub fn show(
    handle: AnyWindowHandle,
    native: Option<Native>,
    kind: Kind,
    at: Instant,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        if let Some(window) = native.and_then(ns_window) {
            if kind == Kind::PopUp {
                // 今の mawok と同じ。アプリを前面にせずに出してキーを入れる
                window.orderFrontRegardless();
                window.makeKeyWindow();
            } else {
                cx.update(|cx| cx.activate(true));
                window.makeKeyAndOrderFront(None);
            }
        }
        cx.update(|cx| {
            let _ = handle.update(cx, |_, window, _| {
                log!(
                    "show: OS show done {:.1} ms after toggle (active={})",
                    ms(at),
                    window.is_window_active()
                );
            });
        });
    })
    .detach();
}

pub fn after_open(_handle: AnyWindowHandle, native: Option<Native>, opts: &Opts, _cx: &mut App) {
    let Some(window) = native.and_then(ns_window) else {
        log!("after_open: no NSWindow");
        return;
    };
    if opts.kind == Kind::Normal {
        if opts.topmost {
            // NSFloatingWindowLevel
            window.setLevel(3);
        }
        // 今の mawok と同じく、ほかのアプリのフルスクリーンの Space にも出す
        window.setCollectionBehavior(
            window.collectionBehavior()
                | NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
    }
    log!(
        "after_open: level={} behavior={:?} key={}",
        window.level(),
        window.collectionBehavior(),
        window.isKeyWindow()
    );
}

pub fn set_activation_token(_token: String) {}

pub fn rss_text() -> String {
    "n/a (measure with footprint/ps)".into()
}

static LAST_KEY_CODE: AtomicU32 = AtomicU32::new(u32::MAX);

pub fn install_key_monitor() {
    let block = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit が渡すイベント
        let code = unsafe { event.as_ref() }.keyCode();
        LAST_KEY_CODE.store(code as u32, Ordering::Relaxed);
        event.as_ptr()
    });
    // SAFETY: 返す値は受けたイベントそのもの
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block)
    };
    // アプリの間ずっと見張る
    std::mem::forget(monitor);
}

/// GPUI のキーと同じキーの、直前に AppKit が受けた keyCode（Carbon の kVK_*）と、その位置の名前
pub fn native_key(_keystroke: &Keystroke) -> String {
    let code = LAST_KEY_CODE.load(Ordering::Relaxed);
    let name = CODES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("?", |(_, n)| n);
    format!("keyCode=0x{code:02x} {name}")
}

const CODES: &[(u32, &str)] = &[
    (0x00, "KeyA"),
    (0x01, "KeyS"),
    (0x02, "KeyD"),
    (0x03, "KeyF"),
    (0x04, "KeyH"),
    (0x05, "KeyG"),
    (0x06, "KeyZ"),
    (0x07, "KeyX"),
    (0x08, "KeyC"),
    (0x09, "KeyV"),
    (0x0B, "KeyB"),
    (0x0C, "KeyQ"),
    (0x0D, "KeyW"),
    (0x0E, "KeyE"),
    (0x0F, "KeyR"),
    (0x10, "KeyY"),
    (0x11, "KeyT"),
    (0x12, "Digit1"),
    (0x13, "Digit2"),
    (0x14, "Digit3"),
    (0x15, "Digit4"),
    (0x16, "Digit6"),
    (0x17, "Digit5"),
    (0x18, "Equal"),
    (0x19, "Digit9"),
    (0x1A, "Digit7"),
    (0x1B, "Minus"),
    (0x1C, "Digit8"),
    (0x1D, "Digit0"),
    (0x1E, "BracketRight"),
    (0x1F, "KeyO"),
    (0x20, "KeyU"),
    (0x21, "BracketLeft"),
    (0x22, "KeyI"),
    (0x23, "KeyP"),
    (0x24, "Enter"),
    (0x25, "KeyL"),
    (0x26, "KeyJ"),
    (0x27, "Quote"),
    (0x28, "KeyK"),
    (0x29, "Semicolon"),
    (0x2A, "Backslash"),
    (0x2B, "Comma"),
    (0x2C, "Slash"),
    (0x2D, "KeyN"),
    (0x2E, "KeyM"),
    (0x2F, "Period"),
    (0x30, "Tab"),
    (0x31, "Space"),
    (0x32, "Backquote"),
    (0x33, "Backspace"),
    (0x35, "Escape"),
    (0x4C, "NumpadEnter"),
    (0x5D, "IntlYen"),
    (0x5E, "IntlRo"),
    (0x66, "Lang2"),
    (0x68, "Lang1"),
    (0x7B, "ArrowLeft"),
    (0x7C, "ArrowRight"),
    (0x7D, "ArrowDown"),
    (0x7E, "ArrowUp"),
];
