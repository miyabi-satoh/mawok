//! AppKit の入力イベントとパネルの操作。
use gpui_kit::{App, Keystroke, Window};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSScreen, NSView, NSWindowCollectionBehavior,
};
use objc2_foundation::{NSPoint, NSRect, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    ptr::NonNull,
    sync::atomic::{AtomicU32, Ordering},
};

static LAST_KEY_CODE: AtomicU32 = AtomicU32::new(u32::MAX);

pub fn install_key_monitor() {
    let block = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit が渡したイベントをそのまま返す。
        LAST_KEY_CODE.store(
            unsafe { event.as_ref() }.keyCode() as u32,
            Ordering::Relaxed,
        );
        event.as_ptr()
    });
    // SAFETY: イベントを変更せずに返す。モニターはアプリの終了まで保持する。
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block)
    };
    std::mem::forget(monitor);
}

pub fn physical_code(_: &Keystroke) -> Option<&'static str> {
    let code = LAST_KEY_CODE.swap(u32::MAX, Ordering::Relaxed);
    CODES
        .iter()
        .find_map(|(value, name)| (*value == code).then_some(*name))
}

include!("macos_codes.rs");

pub fn capture_return_target() -> isize {
    0
}
pub fn return_focus(_: isize) {
    if let Some(main) = objc2::MainThreadMarker::new() {
        NSApplication::sharedApplication(main).hide(None);
    }
}

pub fn set_topmost(window: &Window, enabled: bool, _: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI の NSView は窓の生存中に読み取る。
    let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
    if let Some(window) = view.window() {
        window.setLevel(if enabled { 3 } else { 0 });
    }
}

pub fn bring_to_front(window: &mut Window, cx: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI の NSView はウィンドウが生きている間有効。
    let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
    let Some(window) = view.window() else {
        return;
    };
    cx.spawn(async move |_| {
        window.orderFrontRegardless();
        window.makeKeyWindow();
    })
    .detach();
}

pub fn after_open(window: &Window, topmost: bool, pointer_display: bool, _: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI の NSView は窓が生きている間有効。
    let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
    let Some(window) = view.window() else {
        return;
    };
    // FIX: GPUI の PopUp は CanJoinAllSpaces を付けるが、MoveToActiveSpace と同時に付けると AppKit が
    // NSInternalInconsistencyException を投げて落ちるので外す。Tauri 版のパネルと同じ組み合わせにする（docs/platform.md「パネル」）
    window.setCollectionBehavior(
        (window.collectionBehavior() & !NSWindowCollectionBehavior::CanJoinAllSpaces)
            | NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setLevel(if topmost { 3 } else { 0 });
    let name = NSString::from_str("main");
    if !window.setFrameUsingName(&name) {
        window.center();
    }
    if let Some(main) = objc2::MainThreadMarker::new() {
        for other in NSApplication::sharedApplication(main).windows() {
            if *other != *window && !other.isVisible() && *other.frameAutosaveName() == *name {
                other.setFrameAutosaveName(&NSString::from_str(""));
            }
        }
    }
    if !window.setFrameAutosaveName(&name) {
        log::warn!("couldn't track the text window frame");
    }
    if let Some(main) = objc2::MainThreadMarker::new() {
        let rect = |frame: NSRect| mawok_core::placement::Rect {
            x: frame.origin.x.round() as i32,
            y: frame.origin.y.round() as i32,
            width: frame.size.width.round() as i32,
            height: frame.size.height.round() as i32,
        };
        let displays: Vec<_> = NSScreen::screens(main)
            .iter()
            .map(|screen| mawok_core::placement::Display {
                bounds: rect(screen.frame()),
                work_area: rect(screen.visibleFrame()),
                scale: 1.0,
            })
            .collect();
        let mut frame = rect(window.frame());
        if pointer_display {
            let mouse = NSEvent::mouseLocation();
            if let Some((x, y)) = mawok_core::placement::move_to_display_at(
                frame,
                &displays,
                (mouse.x.floor() as i32, mouse.y.floor() as i32),
            ) {
                frame.x = x;
                frame.y = y;
            }
        }
        let areas: Vec<_> = displays.iter().map(|display| display.work_area).collect();
        let (x, y) = mawok_core::placement::fit(frame, &areas);
        window.setFrameOrigin(NSPoint::new(f64::from(x), f64::from(y)));
    }
}
