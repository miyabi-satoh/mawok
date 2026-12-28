//! Windows のキーフックとウィンドウ操作。
use ::windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_USE_IMMERSIVE_DARK_MODE,
            DwmGetWindowAttribute, DwmSetWindowAttribute,
        },
        Gdi::{
            GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
    },
    System::Threading::GetCurrentThreadId,
    UI::Input::Ime::{
        CPS_CANCEL, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
    },
    UI::Input::KeyboardAndMouse::{GetActiveWindow, GetKeyState, VK_SHIFT},
    UI::WindowsAndMessaging::{
        CallNextHookEx, DefWindowProcW, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetClassNameW,
        GetCursorPos, GetForegroundWindow, GetTopWindow, GetWindow, GetWindowLongW, GetWindowRect,
        HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindowVisible, SW_HIDE, SW_SHOW,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SetForegroundWindow, SetWindowLongW, SetWindowPos, SetWindowsHookExW, ShowWindow,
        WH_KEYBOARD, WM_NCACTIVATE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_MAXIMIZEBOX,
    },
};
use ::windows::core::BOOL;
use gpui_kit::{AnyWindowHandle, App, AsyncApp, Keystroke, PlatformDisplay, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};

static LAST_KEY: AtomicU32 = AtomicU32::new(u32::MAX);

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (lparam.0 >> 31) & 1 == 0 {
        let scan = ((lparam.0 >> 16) & 0xff) as u32 | ((((lparam.0 >> 24) & 1) as u32) << 8);
        LAST_KEY.store(scan, Ordering::Relaxed);
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
pub fn install_key_monitor() {
    if let Err(error) =
        unsafe { SetWindowsHookExW(WH_KEYBOARD, Some(keyboard_hook), None, GetCurrentThreadId()) }
    {
        log::warn!("couldn't install keyboard hook: {error}");
    }
}
pub fn physical_code(_: &Keystroke, _: bool) -> Option<&'static str> {
    super::code_name(CODES, LAST_KEY.swap(u32::MAX, Ordering::Relaxed))
}

/// 今受けているキーを、Shift を押しながら打ったか
pub fn shift_pressed(_: &Window) -> bool {
    unsafe { GetKeyState(i32::from(VK_SHIFT.0)) < 0 }
}

/// 等幅の総称（monospace）で使う書体
pub fn monospace_font() -> &'static str {
    "Consolas"
}
include!("windows_codes.rs");

/// 見えていて、フォーカスを戻せる窓か
fn shown(hwnd: HWND) -> bool {
    if hwnd.is_invalid()
        || !unsafe { IsWindowVisible(hwnd) }.as_bool()
        || unsafe { IsIconic(hwnd) }.as_bool()
    {
        return false;
    }
    let mut cloaked = 0u32;
    if unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    }
    .is_ok()
        && cloaked != 0
    {
        return false;
    }
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd, &mut name) }.max(0) as usize;
    !matches!(
        String::from_utf16_lossy(&name[..n]).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// 前面の窓が分からないときに、重なりの順から選んでよい窓か。浮かせて出す小さな窓は、使っていた窓とは限らないので選ばない
fn usable(hwnd: HWND) -> bool {
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    shown(hwnd) && style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0
}

pub fn capture_return_target() -> isize {
    // 前面にあった窓は、ツールウィンドウでも利用者が使っていたもの
    let foreground = unsafe { GetForegroundWindow() };
    if shown(foreground) {
        return foreground.0 as isize;
    }
    let mut next = unsafe { GetTopWindow(None) }.ok();
    while let Some(window) = next {
        if usable(window) {
            return window.0 as isize;
        }
        next = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok();
    }
    0
}
pub fn return_focus(target: isize) {
    if target != 0 {
        let _ = unsafe { SetForegroundWindow(HWND(target as *mut _)) };
    }
}

/// 窓が OS の入力フォーカスを持っているか。X11 の掴みの回避（platform/linux.rs）で、ほかの OS では `is_window_active` だけで足りる
pub fn holds_input_focus(_: &Window) -> bool {
    false
}

/// 窓の HWND の値。GPUI の受け口から戻った後の処理に渡せるよう、数で持つ
fn raw_hwnd(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// 窓を出しているディスプレイ。
// FIX: GPUI の `Window::display` は、窓が前のディスプレイの座標から出るまで前の値を返す。拡大率の違うディスプレイが並ぶと
// 座標が重なり、移した後も前のディスプレイのままになることがあるので、OS に聞く
pub fn display_of(window: &Window, cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    let hwnd = HWND(raw_hwnd(window)? as *mut _);
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    cx.displays()
        .into_iter()
        .find(|display| u64::from(display.id()) == monitor.0 as u64)
}

/// 最大化のボタンのスタイルを外す。枠は、呼ぶ側が SWP_FRAMECHANGED で引き直す
///
/// # Safety
/// `hwnd` は、このプロセスの窓
unsafe fn remove_maximize_box(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZEBOX.0 as i32));
    }
}

/// 重なりの順の置き場。最前面に保つか、保たないか
fn level(topmost: bool) -> HWND {
    if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    }
}

/// # Safety
/// `hwnd` は、このプロセスの窓
unsafe fn show_in_front(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn set_topmost(window: &Window, enabled: bool, cx: &mut App) {
    let Some(raw) = raw_hwnd(window) else {
        return;
    };
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        if let Err(error) = unsafe {
            SetWindowPos(
                hwnd,
                Some(level(enabled)),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        } {
            // 当てる前に窓が閉じたときなど。設定の値は変えず、次に窓を出すときに当てる
            log::warn!("couldn't change window level: {error}");
        }
    })
    .detach();
}

pub fn bring_to_front(window: &mut Window, cx: &mut App) {
    let Some(raw) = raw_hwnd(window) else {
        return;
    };
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        unsafe { show_in_front(hwnd) };
    })
    .detach();
}

fn rect(value: RECT) -> mawok_core::placement::Rect {
    mawok_core::placement::Rect {
        x: value.left,
        y: value.top,
        width: value.right - value.left,
        height: value.bottom - value.top,
    }
}

pub fn after_open(window: &Window, topmost: bool, pointer_display: bool, cx: &mut App) {
    let Some(raw) = raw_hwnd(window) else {
        return;
    };
    let primary = cx.primary_display().map(|d| d.id());
    let mut monitors = cx.displays();
    monitors.sort_by_key(|d| Some(d.id()) != primary);
    let displays: Vec<_> = monitors
        .into_iter()
        .filter_map(|display| {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = HMONITOR(u64::from(display.id()) as *mut _);
            if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
                return None;
            }
            let bounds = rect(info.rcMonitor);
            let logical_width = f32::from(display.bounds().size.width);
            if logical_width <= 0.0 {
                return None;
            }
            Some(mawok_core::placement::Display {
                bounds,
                work_area: rect(info.rcWork),
                scale: f64::from(bounds.width) / f64::from(logical_width),
            })
        })
        .collect();
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        unsafe {
            // 最大化させない。ツールウィンドウは最大化のボタンを出さないが、
            // スタイルが残るとタイトルのダブルクリックや Win+↑ で最大化する。下の SetWindowPos が枠を引き直す
            remove_maximize_box(hwnd);
            let mut outer = RECT::default();
            if GetWindowRect(hwnd, &raw mut outer).is_ok() {
                let mut visible = RECT::default();
                if DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&raw mut visible).cast(),
                    size_of::<RECT>() as u32,
                )
                .is_err()
                {
                    visible = outer;
                }
                let outer = rect(outer);
                let mut frame = rect(visible);
                let mut ratio = 1.0;
                let mut mouse = POINT::default();
                if pointer_display && GetCursorPos(&raw mut mouse).is_ok() {
                    let point = (mouse.x, mouse.y);
                    if let Some((x, y)) =
                        mawok_core::placement::move_to_display_at(frame, &displays, point)
                    {
                        ratio = mawok_core::placement::resize_ratio(frame, &displays, point);
                        frame.x = x;
                        frame.y = y;
                        frame.width = (f64::from(frame.width) * ratio).round() as i32;
                        frame.height = (f64::from(frame.height) * ratio).round() as i32;
                    }
                }
                let areas: Vec<_> = displays.iter().map(|d| d.work_area).collect();
                let (x, y) = mawok_core::placement::fit(frame, &areas);
                let border_x = (f64::from(visible.left - outer.x) * ratio).round() as i32;
                let border_y = (f64::from(visible.top - outer.y) * ratio).round() as i32;
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    x - border_x,
                    y - border_y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            // ADR: ツールウィンドウにして、タスクバーと Alt+Tab のどちらにも出さない。
            // FIX: gpui-fast は通常の窓に WS_EX_APPWINDOW を付け、残すとタスクバーに出続けるので外す。
            let style = (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & !WS_EX_APPWINDOW.0)
                | WS_EX_TOOLWINDOW.0;
            SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
            let _ = SetWindowPos(
                hwnd,
                Some(level(topmost)),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            // FIX: gpui-fast の窓がホットキーから前面に出ないことがある。
            show_in_front(hwnd);
        }
    })
    .detach();
}

/// OS が描くタイトルバーの明暗を、アプリのテーマに揃える。
/// FIX: gpui-fast-windows は OS のテーマだけで明暗を決めるので、設定の「テーマ」で OS と違うほうを選ぶと、中身とずれる
pub fn set_title_bar_dark(window: &Window, dark: bool, cx: &App) {
    let Some(raw) = raw_hwnd(window) else {
        return;
    };
    let value = BOOL::from(dark);
    if let Err(error) = unsafe {
        DwmSetWindowAttribute(
            HWND(raw as *mut _),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const value).cast(),
            size_of::<BOOL>() as u32,
        )
    } {
        log::warn!("couldn't set the title bar theme: {error}");
        return;
    }
    // FIX: Windows 10 は、属性を変えただけではタイトルバーを描き直さない。前面かどうかの表示を一度逆にして戻し、描き直させる。
    // 窓の手続きを通さず DefWindowProcW を呼ぶので、GPUI には届かない
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return;
            }
            let active = GetActiveWindow() == hwnd;
            for shown in [!active, active] {
                DefWindowProcW(hwnd, WM_NCACTIVATE, WPARAM(usize::from(shown)), LPARAM(0));
            }
        }
    })
    .detach();
}

/// 窓を消す前に隠し、GPUI がそれまでの入力と、ポインターや前面が外れた通知を受け終えるまで待つ。窓を消す処理（windows.rs の remove）が、受け口の外から呼ぶ。
/// FIX: gpui-fast-windows は、窓を捨てても入力の受け口（`callbacks.input`）を外さず、非同期で隠す。隠れるまでの間に
/// ポインターの動きや WM_MOUSELEAVE が届くと、消えた窓を探して「window not found」の ERROR をログに出す
pub async fn hide_before_close(handle: AnyWindowHandle, cx: &mut AsyncApp) {
    let raw = cx.update(|cx| {
        handle
            .update(cx, |_, window, _| raw_hwnd(window))
            .ok()
            .flatten()
    });
    let Some(raw) = raw else {
        return;
    };
    // 受け口の外なので、隠したことで GPUI に同期で届く通知（WM_SHOWWINDOW・ほかの窓の WM_ACTIVATE）は再入しない
    unsafe {
        let _ = ShowWindow(HWND(raw as *mut _), SW_HIDE);
    }
    // 隠す前に積まれたメッセージを受けさせるため、少なくとも1回は timer で待つ
    for turn in 0..50 {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(10))
            .await;
        let (active, hovered) = cx.update(|cx| {
            handle
                .update(cx, |_, window, _| {
                    (window.is_window_active(), window.is_window_hovered())
                })
                .unwrap_or_default()
        });
        // ポインターが外れた通知は届かないことがあるので、長くは待たない
        if !active && (!hovered || turn >= 10) {
            return;
        }
    }
    log::warn!("the window stayed active after hiding it");
}

/// 窓の IME の変換を、確定せずに取り消す関数を返す。窓の操作の受け口から戻った後に呼ぶ。
/// 変換中にコピーして隠すとき、変換を残したまま前面を戻すと、IME が残りを確定して、空にした入力欄へ書き戻すため。
pub fn composition_canceller(window: &Window) -> Option<impl FnOnce() + 'static> {
    let raw = raw_hwnd(window)?;
    Some(move || {
        let hwnd = HWND(raw as *mut _);
        unsafe {
            let context = ImmGetContext(hwnd);
            if context.is_invalid() {
                return;
            }
            if !ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_CANCEL, 0).as_bool() {
                log::warn!("couldn't cancel IME composition");
            }
            let _ = ImmReleaseContext(hwnd, context);
        }
    })
}

/// 設定・使い方・第三者のソフトウェアの窓。最大化のボタンを外す。
/// 位置と大きさは windows.rs が記録から戻す
pub fn prepare_window(window: &Window, _: &str, cx: &mut App) {
    let Some(raw) = raw_hwnd(window) else {
        return;
    };
    // FIX: SetWindowPos は窓の手続きを同期で呼び、GPUI へ再入する。受け口から戻ってから呼ぶ
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        unsafe {
            remove_maximize_box(hwnd);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    })
    .detach();
}
