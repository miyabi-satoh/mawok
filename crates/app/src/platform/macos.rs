//! AppKit の入力イベントとパネルの操作。
use gpui_kit::{App, Keystroke, Window};
use objc2::{
    msg_send,
    runtime::{AnyClass, AnyObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSScreen, NSView, NSWindow, NSWindowButton,
    NSWindowCollectionBehavior,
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

/// VoiceOver などがフォーカスのある要素を聞く先（窓）から、中身のビューへ取り次ぐ。
/// FIX: accesskit の要素のフォーカスは中身のビューが答えるが、GPUI は窓のクラスにこの取り次ぎを入れず、
/// 窓そのものがフォーカスのある要素になる（accesskit_macos の `add_focus_forwarder_to_window_class` と同じもの）
pub fn forward_accessibility_focus() {
    extern "C-unwind" fn focused(window: &NSWindow, _: Sel) -> *mut AnyObject {
        window.contentView().map_or(std::ptr::null_mut(), |view| {
            // SAFETY: NSView はこのメソッドを持ち、返る要素は accesskit が持ち続ける。
            unsafe { msg_send![&*view, accessibilityFocusedUIElement] }
        })
    }
    let imp: extern "C-unwind" fn(&NSWindow, Sel) -> *mut AnyObject = focused;
    for name in [c"GPUIWindow", c"GPUIPanel"] {
        let Some(class) = AnyClass::get(name) else {
            log::warn!("couldn't find the window class {name:?}");
            continue;
        };
        // SAFETY: どちらも NSWindow の子のクラスで、`@@:`（引数なしでオブジェクトを返す）は `focused` の型と同じ。
        // 実行ファイルに静的に入っている関数なので、アプリの終了まで有効
        let added = unsafe {
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(class).cast_mut(),
                sel!(accessibilityFocusedUIElement),
                std::mem::transmute::<
                    extern "C-unwind" fn(&NSWindow, Sel) -> *mut AnyObject,
                    objc2::runtime::Imp,
                >(imp),
                c"@@:".as_ptr(),
            )
        };
        if !added.as_bool() {
            log::warn!("couldn't forward the accessibility focus of {name:?}");
        }
    }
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

/// テキストウィンドウからファイルの窓を出す前に、アプリを前面にする。テキストウィンドウはアプリを前面にしないパネルで、
/// GPUI はファイルの窓をシートでなく別の窓で出す (`beginWithCompletionHandler`) ので、そのままでは窓が前に出ず、キーも
/// 前のアプリに届く (macOS の確かめ、e2e/macos/file-dialog.test.mjs で見つけた)
///
/// 「常に最前面に表示」のテキストウィンドウは、ファイルの窓より上の層にあって覆うので、出している間はふつうの層に下ろす
/// (閉じたら `after_dialog` で戻す)
pub fn activate_for_dialog(window: &Window, cx: &mut App) {
    set_topmost(window, false, cx);
    if let Some(main) = objc2::MainThreadMarker::new() {
        // ADR: macOS 13 も支えるので、14 からの activate でなく activateIgnoringOtherApps を使う
        #[allow(deprecated)]
        NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
    }
}

/// ファイルの窓を閉じた後、テキストウィンドウの層を設定に戻して、前に出す
pub fn after_dialog(window: &mut Window, cx: &mut App) {
    let top = cx
        .global::<crate::settings::Settings>()
        .config
        .text_window_always_on_top;
    set_topmost(window, top, cx);
    bring_to_front(window, cx);
}

/// 窓が OS の入力フォーカスを持っているか。X11 の掴みの回避（platform/linux.rs）で、ほかの OS では `is_window_active` だけで足りる
pub fn holds_input_focus(_: &Window) -> bool {
    false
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
    // NSInternalInconsistencyException を投げて落ちるので外す。パネルに必要な組み合わせにする（docs/platform.md「パネル」）
    window.setCollectionBehavior(
        (window.collectionBehavior() & !NSWindowCollectionBehavior::CanJoinAllSpaces)
            | NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setLevel(if topmost { 3 } else { 0 });
    // 拡大のボタンは押せなくする。GPUI の PopUp は最小化だけを外す
    if let Some(zoom) = window.standardWindowButton(NSWindowButton::ZoomButton) {
        zoom.setEnabled(false);
    }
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

/// 設定・使い方・第三者のソフトウェアの窓。前回の位置と大きさを AppKit の記録で戻して追い、
/// 画面の外なら画面の中へ寄せる。拡大のボタンは押せなくする（spec/07-settings.md「設定画面」）
pub fn prepare_window(window: &Window, name: &str, _: &mut App) {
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
    if let Some(zoom) = window.standardWindowButton(NSWindowButton::ZoomButton) {
        zoom.setEnabled(false);
    }
    let name = NSString::from_str(name);
    if !window.setFrameUsingName(&name) {
        window.center();
    }
    if let Some(main) = objc2::MainThreadMarker::new() {
        // 閉じた前の窓が同じ名前を持ったままだと、新しい窓に名前を付けられない
        for other in NSApplication::sharedApplication(main).windows() {
            if *other != *window && !other.isVisible() && *other.frameAutosaveName() == *name {
                other.setFrameAutosaveName(&NSString::from_str(""));
            }
        }
    }
    if !window.setFrameAutosaveName(&name) {
        log::warn!("couldn't track the window frame");
    }
    fit_on_screen(&window);
}

fn fit_on_screen(window: &NSWindow) {
    let Some(main) = objc2::MainThreadMarker::new() else {
        return;
    };
    let rect = |frame: NSRect| mawok_core::placement::Rect {
        x: frame.origin.x.round() as i32,
        y: frame.origin.y.round() as i32,
        width: frame.size.width.round() as i32,
        height: frame.size.height.round() as i32,
    };
    let areas: Vec<_> = NSScreen::screens(main)
        .iter()
        .map(|screen| rect(screen.visibleFrame()))
        .collect();
    let (x, y) = mawok_core::placement::fit(rect(window.frame()), &areas);
    window.setFrameOrigin(NSPoint::new(f64::from(x), f64::from(y)));
}
