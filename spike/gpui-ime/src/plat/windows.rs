//! Windows。OS の非表示は ShowWindow（haruka の hide_windows.rs）、直前のアプリへのフォーカスは今の mawok の focus.rs と同じく
//! 出す前に前面の窓を控えて、隠す前に SetForegroundWindow で戻す。
//! キーの物理的な位置は、GPUI より先にスレッドのキーボードのフック（WH_KEYBOARD）でスキャンコードを控えて読む。

use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId},
    },
    UI::WindowsAndMessaging::{
        CallNextHookEx, GW_HWNDNEXT, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetTopWindow,
        GetWindow, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, HWND_TOPMOST,
        IsIconic, IsWindowVisible, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetForegroundWindow, SetWindowPos, SetWindowsHookExW, ShowWindow, WH_KEYBOARD,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    },
};

use crate::{HideMode, Kind, Opts, log::log, ms};

#[derive(Clone, Copy, Default, Debug)]
pub struct ReturnTarget(isize);

#[derive(Clone, Copy, Debug)]
pub struct Native(isize);

fn hwnd(value: isize) -> HWND {
    value as HWND
}

pub fn native_of(window: &Window) -> Option<Native> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(Native(handle.hwnd.get())),
        _ => None,
    }
}

/// Alt+Tab に出るような、ユーザーが使っている窓か（自分のプロセスの窓は除く）
fn usable(window: HWND) -> bool {
    unsafe {
        if window.is_null() || IsWindowVisible(window) == 0 || IsIconic(window) != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == GetCurrentProcessId() {
            return false;
        }
        let ex = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 {
            return false;
        }
        let mut cloaked = 0u32;
        let read = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        if read >= 0 && cloaked != 0 {
            return false;
        }
        let mut class = [0u16; 32];
        let len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..len.max(0) as usize]);
        !matches!(class.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

pub fn capture_return_target() -> ReturnTarget {
    unsafe {
        let foreground = GetForegroundWindow();
        if usable(foreground) {
            return ReturnTarget(foreground as isize);
        }
        let mut next = GetTopWindow(std::ptr::null_mut());
        while !next.is_null() {
            if usable(next) {
                return ReturnTarget(next as isize);
            }
            next = GetWindow(next, GW_HWNDNEXT);
        }
    }
    ReturnTarget(0)
}

pub fn frontmost_app() -> String {
    unsafe {
        let window = GetForegroundWindow();
        let mut title = [0u16; 128];
        let len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        format!(
            "{:#x} {:?}",
            window as isize,
            String::from_utf16_lossy(&title[..len.max(0) as usize])
        )
    }
}

/// FIX: SetForegroundWindow・ShowWindow は、その場で自分の窓に WM_ACTIVATE などを送り、gpui-fast はその受け口で App を借りる。
/// App を借りている間に呼ぶと二重に借りて落ちるので、`cx.spawn` の中で呼ぶ（haruka の hide_windows.rs）。
/// 戻り先を前面にしてから隠す。先に隠すと、前面がどこへ行くかは OS 任せになり、前面にする権利も失う
pub fn hide(
    handle: AnyWindowHandle,
    native: Option<Native>,
    mode: HideMode,
    return_to: Option<ReturnTarget>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        if let Some(target) = return_to
            && target.0 != 0
        {
            let ok = unsafe { SetForegroundWindow(hwnd(target.0)) };
            log!(
                "hide: SetForegroundWindow(return target {:#x}) = {ok}",
                target.0
            );
        }
        match (mode, native) {
            (HideMode::Os, Some(native)) => unsafe {
                ShowWindow(hwnd(native.0), SW_HIDE);
            },
            _ => {
                cx.update(|cx| {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                });
            }
        }
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        log!("hide: foreground 200 ms later = {}", frontmost_app());
    })
    .detach();
}

pub fn show(
    handle: AnyWindowHandle,
    native: Option<Native>,
    _kind: Kind,
    at: Instant,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        if let Some(native) = native {
            let ok = unsafe {
                ShowWindow(hwnd(native.0), SW_SHOW);
                SetForegroundWindow(hwnd(native.0))
            };
            log!("show: ShowWindow + SetForegroundWindow = {ok}");
        }
        cx.update(|cx| {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
            cx.activate(true);
        });
        log!(
            "show: OS show done {:.1} ms after toggle; foreground={}",
            ms(at),
            frontmost_app()
        );
    })
    .detach();
}

pub fn after_open(_handle: AnyWindowHandle, native: Option<Native>, opts: &Opts, cx: &mut App) {
    let Some(native) = native else {
        return;
    };
    let topmost = opts.topmost && opts.kind == Kind::Normal;
    cx.spawn(async move |_| {
        if topmost {
            unsafe {
                SetWindowPos(
                    hwnd(native.0),
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
        }
        let foreground = unsafe { GetForegroundWindow() } as isize;
        log!(
            "after_open: topmost={topmost} foreground is ours={}",
            foreground == native.0
        );
        // FIX: gpui-fast の open_window（focus: true）は、ホットキーから作った窓を前面にも表示にもしないことがある
        // （初めて作った窓は次の入力まで描かれない）。出すときの show と同じく、OS の呼び出しで出して前面にする
        if foreground != native.0 {
            let ok = unsafe {
                ShowWindow(hwnd(native.0), SW_SHOW);
                SetForegroundWindow(hwnd(native.0))
            };
            let foreground = unsafe { GetForegroundWindow() } as isize;
            log!(
                "after_open: ShowWindow + SetForegroundWindow = {ok}; foreground is ours={}",
                foreground == native.0
            );
        }
    })
    .detach();
}

pub fn set_activation_token(_token: String) {}

pub fn rss_text() -> String {
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok == 0 {
        return "n/a".into();
    }
    format!(
        "working set {} KB, private {} KB",
        counters.WorkingSetSize / 1024,
        counters.PagefileUsage / 1024
    )
}

/// スキャンコード（拡張のビットを 0x100 に）と仮想キーコード
static LAST_KEY: AtomicU32 = AtomicU32::new(u32::MAX);

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (lparam >> 31) & 1 == 0 {
        let scan = ((lparam >> 16) & 0xff) as u32 | ((((lparam >> 24) & 1) as u32) << 8);
        LAST_KEY.store((scan << 16) | (wparam as u32 & 0xffff), Ordering::Relaxed);
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

pub fn install_key_monitor() {
    let hook = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD,
            Some(keyboard_hook),
            std::ptr::null_mut(),
            GetCurrentThreadId(),
        )
    };
    if hook.is_null() {
        log!("keyboard hook could not be installed");
    }
}

pub fn native_key(_keystroke: &Keystroke) -> String {
    let last = LAST_KEY.load(Ordering::Relaxed);
    if last == u32::MAX {
        return "none".into();
    }
    let (scan, vk) = (last >> 16, last & 0xffff);
    let name = CODES
        .iter()
        .find(|(c, _)| *c == scan)
        .map_or("?", |(_, n)| n);
    format!("scan=0x{scan:03x} vk=0x{vk:02x} {name}")
}

const CODES: &[(u32, &str)] = &[
    (0x01, "Escape"),
    (0x02, "Digit1"),
    (0x03, "Digit2"),
    (0x04, "Digit3"),
    (0x05, "Digit4"),
    (0x06, "Digit5"),
    (0x07, "Digit6"),
    (0x08, "Digit7"),
    (0x09, "Digit8"),
    (0x0A, "Digit9"),
    (0x0B, "Digit0"),
    (0x0C, "Minus"),
    (0x0D, "Equal"),
    (0x0E, "Backspace"),
    (0x0F, "Tab"),
    (0x10, "KeyQ"),
    (0x11, "KeyW"),
    (0x12, "KeyE"),
    (0x13, "KeyR"),
    (0x14, "KeyT"),
    (0x15, "KeyY"),
    (0x16, "KeyU"),
    (0x17, "KeyI"),
    (0x18, "KeyO"),
    (0x19, "KeyP"),
    (0x1A, "BracketLeft"),
    (0x1B, "BracketRight"),
    (0x1C, "Enter"),
    (0x1E, "KeyA"),
    (0x1F, "KeyS"),
    (0x20, "KeyD"),
    (0x21, "KeyF"),
    (0x22, "KeyG"),
    (0x23, "KeyH"),
    (0x24, "KeyJ"),
    (0x25, "KeyK"),
    (0x26, "KeyL"),
    (0x27, "Semicolon"),
    (0x28, "Quote"),
    (0x29, "Backquote"),
    (0x2B, "Backslash"),
    (0x2C, "KeyZ"),
    (0x2D, "KeyX"),
    (0x2E, "KeyC"),
    (0x2F, "KeyV"),
    (0x30, "KeyB"),
    (0x31, "KeyN"),
    (0x32, "KeyM"),
    (0x33, "Comma"),
    (0x34, "Period"),
    (0x35, "Slash"),
    (0x39, "Space"),
    (0x70, "KanaMode"),
    (0x73, "IntlRo"),
    (0x79, "Convert"),
    (0x7B, "NonConvert"),
    (0x7D, "IntlYen"),
    (0x11C, "NumpadEnter"),
    (0x148, "ArrowUp"),
    (0x14B, "ArrowLeft"),
    (0x14D, "ArrowRight"),
    (0x150, "ArrowDown"),
];
