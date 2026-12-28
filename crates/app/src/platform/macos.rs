//! AppKit の入力イベントとパネルの操作。
use gpui_kit::{App, Keystroke, Window};
use objc2::{
    ClassType, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, NSObjectProtocol, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSScreen, NSView,
    NSWindow, NSWindowButton, NSWindowCollectionBehavior,
};
use objc2_foundation::{NSPoint, NSRect, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    ptr::NonNull,
    sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};

static LAST_KEY_CODE: AtomicU32 = AtomicU32::new(u32::MAX);
/// 最後のキーを、Shift を押しながら打ったか
static LAST_KEY_SHIFTED: AtomicBool = AtomicBool::new(false);
/// 利用者が、ほかのアプリへ移る操作を最後にした時刻（起動してからの秒数の `f64` のビット）
static LAST_LEAVING_PRESS: AtomicU64 = AtomicU64::new(0);

/// 押したキーの番号と、ほかのアプリへ移る操作の時刻を覚える。
/// ほかのアプリへ移る操作は、Mawok のほかへ向けたマウスのボタンと、Shift のほかの修飾キー。
/// Cmd+Tab や、ランチャーを呼ぶキー・操作スペースを移るキーは、修飾キーだけが Mawok に届く。
/// ADR: `CGEventSourceSecondsSinceLastEventType` は使わない。macOS 27 では 0.5 秒ごとにまとめて更新され、押した直後には前の操作の時刻を返す
pub fn install_key_monitor() {
    fn leaving(event: &NSEvent) {
        LAST_LEAVING_PRESS.store(event.timestamp().to_bits(), Ordering::Relaxed);
    }
    let received = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit が渡したイベントをそのまま返す。
        let pressed = unsafe { event.as_ref() };
        // キーの番号は、ほかの種類のイベントから読むと例外になることがある
        if pressed.r#type() == NSEventType::KeyDown {
            LAST_KEY_CODE.store(pressed.keyCode() as u32, Ordering::Relaxed);
            LAST_KEY_SHIFTED.store(
                pressed
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Shift),
                Ordering::Relaxed,
            );
        } else if pressed.modifierFlags().intersects(
            NSEventModifierFlags::Command
                | NSEventModifierFlags::Control
                | NSEventModifierFlags::Option,
        ) {
            leaving(pressed);
        }
        event.as_ptr()
    });
    // SAFETY: イベントを変更せずに返す。
    let local = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::KeyDown | NSEventMask::FlagsChanged,
            &received,
        )
    };
    let elsewhere = block2::RcBlock::new(|event: NonNull<NSEvent>| {
        // SAFETY: AppKit が渡したイベントを読むだけ。
        leaving(unsafe { event.as_ref() });
    });
    // ほかのアプリに届くイベントのうち、マウスは許可がなくても受け取れる（キーはアクセシビリティの許可が要る）
    let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
        NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown,
        &elsewhere,
    );
    // モニターはアプリの終了まで保持する
    std::mem::forget((local, global));
}

/// 利用者が、ほかのアプリへ移る操作を最後にしてからの時間。まだしていなければ、起動してからの時間
pub fn since_last_leaving_press() -> std::time::Duration {
    // NSEvent の時刻と同じ、起動してからの秒数
    let now = objc2_foundation::NSProcessInfo::processInfo().systemUptime();
    let pressed_at = f64::from_bits(LAST_LEAVING_PRESS.load(Ordering::Relaxed));
    std::time::Duration::try_from_secs_f64(now - pressed_at).unwrap_or_default()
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

pub fn physical_code(_: &Keystroke, _: bool) -> Option<&'static str> {
    super::code_name(CODES, LAST_KEY_CODE.swap(u32::MAX, Ordering::Relaxed))
}

/// 今受けているキーを、Shift を押しながら打ったか
pub fn shift_pressed(_: &Window) -> bool {
    LAST_KEY_SHIFTED.load(Ordering::Relaxed)
}

/// 等幅の総称（monospace）で使う書体
pub fn monospace_font() -> &'static str {
    "Menlo"
}

include!("macos_codes.rs");

/// テキストウィンドウを出す前の、前面のアプリのプロセス ID。0 は分からない
pub fn capture_return_target() -> isize {
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map_or(0, |app| app.processIdentifier() as isize)
}

/// 出す前のアプリへフォーカスを戻す。ほかの Mawok の窓（設定・使い方など）が出ていなければ、アプリごと隠し、
/// 前のアプリを AppKit に前へ出させる。出ていれば、隠すとその窓まで消えるので、隠さずに前のアプリ（`target`）を前に出す。
/// 前のアプリが Mawok なら（設定の窓から出した）、何もせず、その窓をキーウィンドウに残す
pub fn return_focus(target: isize) {
    let Some(main) = objc2::MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main);
    // メニューバーのアイコンの窓は、メインウィンドウにならないので数えない。テキストウィンドウ（GPUI の
    // PopUp は NSPanel）は、閉じた直後もまだ見えていて、メインウィンドウにもなれると返すので、NSPanel で外す
    let others = app.windows().iter().any(|window| {
        window.isVisible()
            && window.canBecomeMainWindow()
            && !window.isKindOfClass(objc2_app_kit::NSPanel::class())
    });
    if !others {
        app.hide(None);
        return;
    }
    let own = std::process::id() as isize;
    if target == 0 || target == own {
        return;
    }
    if let Some(previous) =
        objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(target as i32)
    {
        // ADR: macOS 13 も支えるので、14 から無視される ActivateIgnoringOtherApps を付けたままにする
        #[allow(deprecated)]
        previous.activateWithOptions(
            objc2_app_kit::NSApplicationActivationOptions::ActivateIgnoringOtherApps,
        );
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
    set_topmost(window, crate::draft::stays_on_top(cx), cx);
    bring_to_front(window, cx);
}

/// 窓が OS の入力フォーカスを持っているか。X11 の掴みの回避（platform/linux.rs）で、ほかの OS では `is_window_active` だけで足りる
pub fn holds_input_focus(_: &Window) -> bool {
    false
}

fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: GPUI の NSView は窓が生きている間有効。
    let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
    view.window()
}

/// 窓の層。最前面に保つなら NSFloatingWindowLevel、でなければ NSNormalWindowLevel
fn level(topmost: bool) -> isize {
    if topmost { 3 } else { 0 }
}

pub fn set_topmost(window: &Window, enabled: bool, _: &mut App) {
    if let Some(window) = ns_window(window) {
        window.setLevel(level(enabled));
    }
}

pub fn bring_to_front(window: &mut Window, cx: &mut App) {
    let Some(window) = ns_window(window) else {
        return;
    };
    cx.spawn(async move |_| {
        window.orderFrontRegardless();
        window.makeKeyWindow();
    })
    .detach();
}

pub fn after_open(window: &Window, topmost: bool, pointer_display: bool, _: &mut App) {
    let Some(window) = ns_window(window) else {
        return;
    };
    // FIX: GPUI の PopUp は CanJoinAllSpaces を付けるが、MoveToActiveSpace と同時に付けると AppKit が
    // NSInternalInconsistencyException を投げて落ちるので外す。パネルに必要な組み合わせにする（docs/platform.md「パネル」）
    window.setCollectionBehavior(
        (window.collectionBehavior() & !NSWindowCollectionBehavior::CanJoinAllSpaces)
            | NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    // 設定を開いたままほかのアプリへ移っても、出したままにする（パネルは、アプリが非アクティブになると隠れるのが既定）
    window.setHidesOnDeactivate(false);
    window.setLevel(level(topmost));
    track_frame(&window, "main", pointer_display);
}

/// 設定・使い方・第三者のソフトウェアの窓。前回の位置と大きさを AppKit の記録で戻して追い、
/// 画面の外なら画面の中へ寄せる。拡大のボタンは押せなくする
pub fn prepare_window(window: &Window, name: &str, _: &mut App) {
    let Some(window) = ns_window(window) else {
        return;
    };
    // FIX: 全画面の指定がない窓では、AppKit が全画面にできるかを読むたびに計算し直す。答えが変わった後の最初の読み取りが、
    // タイトルバーのビューを順に見ている途中に当たると、その場で全画面のボタンを足して例外で落ちる。Dock に出ている間の
    // 答えと同じ値を指定して、計算させない（docs/platform.md「macOS」）
    window.setCollectionBehavior(
        window.collectionBehavior() | NSWindowCollectionBehavior::FullScreenPrimary,
    );
    track_frame(&window, name, false);
}

/// 前回の位置と大きさを `name` の記録から戻して追い、画面の中へ寄せる。拡大のボタンは押せなくする
/// （GPUI の PopUp は最小化だけを外す）。`pointer_display` なら、マウスポインターのあるディスプレイへ移す
fn track_frame(window: &NSWindow, name: &str, pointer_display: bool) {
    if let Some(zoom) = window.standardWindowButton(NSWindowButton::ZoomButton) {
        zoom.setEnabled(false);
    }
    let autosave = NSString::from_str(name);
    if !window.setFrameUsingName(&autosave) {
        window.center();
    }
    let main = objc2::MainThreadMarker::new();
    if let Some(main) = main {
        // 閉じた前の窓が同じ名前を持ったままだと、新しい窓に名前を付けられない
        for other in NSApplication::sharedApplication(main).windows() {
            if *other != *window && !other.isVisible() && *other.frameAutosaveName() == *autosave {
                other.setFrameAutosaveName(&NSString::from_str(""));
            }
        }
    }
    if !window.setFrameAutosaveName(&autosave) {
        log::warn!("couldn't track the frame of the {name} window");
    }
    let Some(main) = main else {
        return;
    };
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

/// フォルダーを1つ選ぶ窓を、`start` を最初の場所にし、`message` を窓の上の案内にして出す。ボタンは OS の既定の
/// 「開く」のまま。選んだフォルダーを送り、取り消されたら None を送る。
/// FIX: gpui の `PathPromptOptions` には最初の場所が無いので、NSOpenPanel を直接出す（出し方は gpui-fast-macos の
/// `prompt_for_paths` に合わせる）
pub fn prompt_for_folder(
    start: &std::path::Path,
    message: &str,
) -> gpui_kit::base::async_util::Receiver<Option<std::path::PathBuf>> {
    use block2::RcBlock;
    use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::NSURL;

    let (sender, receiver) = gpui_kit::base::async_util::unbounded();
    // AppKit の窓は主スレッドでしか触れない。設定の画面のボタンから呼ぶので、ふつうは主スレッドにいる
    if objc2::MainThreadMarker::new().is_none() {
        log::warn!("the open panel was requested off the main thread");
        let _ = sender.try_send(None);
        return receiver;
    }
    // FIX: openPanel は nonnull の注釈に反して nil を返すことがある（gpui-fast-macos と同じ扱い）
    let panel: Option<Retained<NSOpenPanel>> =
        unsafe { msg_send![objc2::class!(NSOpenPanel), openPanel] };
    let Some(panel) = panel else {
        log::warn!("macOS couldn't create the open panel");
        let _ = sender.try_send(None);
        return receiver;
    };
    // FIX: macOS は、パネルで前に開いた場所を identifier ごとに覚え、付けなければ保存のパネルと共通になる。
    // 共通だと、保存のパネルが、渡した場所の代わりに、ここで選んだフォルダーをまれに出す（docs/platform.md「macOS のサンドボックス」）
    panel.setIdentifier(Some(&NSString::from_str("settings-folder")));
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(true);
    panel.setResolvesAliases(false);
    panel.setMessage(Some(&NSString::from_str(message)));
    let url =
        NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&start.to_string_lossy()), true);
    panel.setDirectoryURL(Some(&url));
    let handler = RcBlock::new({
        let panel = panel.clone();
        move |response: NSModalResponse| {
            let picked = (response == NSModalResponseOK)
                .then(|| panel.URLs().firstObject())
                .flatten()
                .and_then(|url| url.path())
                .map(|path| std::path::PathBuf::from(path.to_string()));
            let _ = sender.try_send(picked);
        }
    });
    panel.beginWithCompletionHandler(&handler);
    receiver
}

/// iCloud Drive のファイルを落とし始める（`super::download_settings`）
pub fn download(paths: impl Iterator<Item = std::path::PathBuf>) {
    let manager = objc2_foundation::NSFileManager::defaultManager();
    for path in paths {
        let url =
            objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        match manager.startDownloadingUbiquitousItemAtURL_error(&url) {
            Ok(()) => log::info!("started downloading {} from iCloud Drive", path.display()),
            Err(error) => log::warn!(
                "couldn't start downloading {} from iCloud Drive: {}",
                path.display(),
                error.localizedDescription()
            ),
        }
    }
}
