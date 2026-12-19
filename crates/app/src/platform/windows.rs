//! Windows のキーフックとウィンドウ操作。
use ::windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_USE_IMMERSIVE_DARK_MODE,
            DwmGetWindowAttribute, DwmSetWindowAttribute,
        },
        Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO},
    },
    System::Threading::GetCurrentThreadId,
    UI::Input::Ime::{
        CPS_CANCEL, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
    },
    UI::Input::KeyboardAndMouse::GetActiveWindow,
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
use gpui_kit::{AnyWindowHandle, App, AsyncApp, Keystroke, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicU32, Ordering};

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
pub fn physical_code(_: &Keystroke) -> Option<&'static str> {
    let code = LAST_KEY.swap(u32::MAX, Ordering::Relaxed);
    CODES
        .iter()
        .find_map(|(value, name)| (*value == code).then_some(*name))
}
include!("windows_codes.rs");

fn usable(hwnd: HWND) -> bool {
    if hwnd.is_invalid()
        || !unsafe { IsWindowVisible(hwnd) }.as_bool()
        || unsafe { IsIconic(hwnd) }.as_bool()
    {
        return false;
    }
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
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

pub fn capture_return_target() -> isize {
    let foreground = unsafe { GetForegroundWindow() };
    if usable(foreground) {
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

pub fn set_topmost(window: &Window, enabled: bool, cx: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let raw = handle.hwnd.get();
    cx.spawn(async move |cx| {
        let hwnd = HWND(raw as *mut _);
        if let Err(error) = unsafe {
            SetWindowPos(
                hwnd,
                Some(if enabled {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        } {
            log::warn!("couldn't change window level: {error}");
            cx.update(|cx| {
                let config = &mut cx.global_mut::<crate::settings::Settings>().config;
                if config.text_window_always_on_top == enabled {
                    config.text_window_always_on_top = !enabled;
                }
            });
        }
    })
    .detach();
}

pub fn bring_to_front(window: &mut Window, cx: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let raw = handle.hwnd.get();
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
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
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let raw = handle.hwnd.get();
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
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZEBOX.0 as i32));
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
                    let overlaps = |d: &mawok_core::placement::Display| {
                        let x = (frame.x + frame.width).min(d.bounds.x + d.bounds.width)
                            - frame.x.max(d.bounds.x);
                        let y = (frame.y + frame.height).min(d.bounds.y + d.bounds.height)
                            - frame.y.max(d.bounds.y);
                        i64::from(x.max(0)) * i64::from(y.max(0))
                    };
                    let current = displays
                        .iter()
                        .max_by_key(|d| overlaps(d))
                        .filter(|d| overlaps(d) > 0);
                    let target = displays.iter().find(|d| {
                        (d.bounds.x..d.bounds.x + d.bounds.width).contains(&mouse.x)
                            && (d.bounds.y..d.bounds.y + d.bounds.height).contains(&mouse.y)
                    });
                    if let (Some(from), Some(to)) = (current, target) {
                        ratio = to.scale / from.scale;
                    }
                    if let Some((x, y)) = mawok_core::placement::move_to_display_at(
                        frame,
                        &displays,
                        (mouse.x, mouse.y),
                    ) {
                        frame.x = x;
                        frame.y = y;
                        frame.width = (f64::from(frame.width) * ratio).round() as i32;
                        frame.height = (f64::from(frame.height) * ratio).round() as i32;
                    } else {
                        ratio = 1.0;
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
                Some(if topmost {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            // FIX: gpui-fast の窓がホットキーから前面に出ないことがある。
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    })
    .detach();
}

/// OS が描くタイトルバーの明暗を、アプリのテーマに揃える。
/// FIX: gpui-fast-windows は OS のテーマだけで明暗を決めるので、設定の「テーマ」で OS と違うほうを選ぶと、中身とずれる
pub fn set_title_bar_dark(window: &Window, dark: bool, cx: &App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let raw = handle.hwnd.get();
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

/// 窓を消す前に隠し、GPUI が前面から外れた知らせを受け終えるまで待つ。窓を消す処理（windows.rs の close_window）が、受け口の外から呼ぶ。
/// FIX: gpui-fast-windows は、前面から外れた知らせ（WM_ACTIVATE）を後で動く処理として GPUI に渡す。窓を消した後にその処理が動くと、
/// 消えた窓を探して「window not found」の ERROR をログに出す。隠して知らせを先に済ませてから消す
pub async fn hide_before_close(handle: AnyWindowHandle, cx: &mut AsyncApp) {
    let raw = cx.update(|cx| {
        handle
            .update(cx, |_, window, _| {
                match HasWindowHandle::window_handle(window) {
                    Ok(handle) => match handle.as_raw() {
                        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
                        _ => None,
                    },
                    Err(_) => None,
                }
            })
            .ok()
            .flatten()
    });
    let Some(raw) = raw else {
        return;
    };
    // 受け口の外なので、隠したことで GPUI に同期で届く知らせ（WM_SHOWWINDOW・ほかの窓の WM_ACTIVATE）は再入しない
    unsafe {
        let _ = ShowWindow(HWND(raw as *mut _), SW_HIDE);
    }
    // 知らせはメッセージの処理の後に動くので、待つ間もメッセージを回す（timer で待つ）。前面でなかった窓には知らせが来ないので、すぐ抜ける
    for _ in 0..50 {
        let active = cx.update(|cx| {
            handle
                .update(cx, |_, window, _| window.is_window_active())
                .unwrap_or(false)
        });
        if !active {
            return;
        }
        cx.background_executor()
            .timer(std::time::Duration::from_millis(10))
            .await;
    }
    log::warn!("the window stayed active after hiding it");
}

/// 窓の IME の変換を、確定せずに取り消す関数を返す。窓の操作の受け口から戻った後に呼ぶ。
/// 変換中にコピーして隠すとき、変換を残したまま前面を戻すと、IME が残りを確定して、空にした入力欄へ書き戻すため。
pub fn composition_canceller(window: &Window) -> Option<impl FnOnce() + 'static> {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return None;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    let raw = handle.hwnd.get();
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

/// 設定・使い方・第三者のソフトウェアの窓。最大化のボタンを外す（spec/07-settings.md「設定画面」）。
/// 位置と大きさは windows.rs が記録から戻す
pub fn prepare_window(window: &Window, _: &str, cx: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let raw = handle.hwnd.get();
    // FIX: SetWindowPos は窓の手続きを同期で呼び、GPUI へ再入する。受け口から戻ってから呼ぶ
    cx.spawn(async move |_| {
        let hwnd = HWND(raw as *mut _);
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZEBOX.0 as i32));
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
