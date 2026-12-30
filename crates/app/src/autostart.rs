//! ログイン時の起動と、起動時に OS の状態へ設定を合わせる判断。
use crate::{hooks::Hooks, settings::Settings};
use gpui_kit::App;
use mawok_core::{
    i18n::Lang,
    launch::{AutostartAtLaunch, autostart_at_launch},
    messages::Msg,
};

/// ログイン項目を読めなかった・変えられなかった理由
#[derive(Clone, Debug, PartialEq)]
pub enum AutostartError {
    /// OS が返した失敗。文はログにだけ残し、画面には出さない
    Os(String),
    /// 利用者がタスクマネージャーや Windows の設定（スタートアップ アプリ）でオフにしていて、アプリからは戻せない（MSIX 版）
    #[cfg_attr(not(windows), allow(dead_code))]
    TurnedOffInWindows,
    /// 利用者が macOS のシステム設定（ログイン項目）でオフにしていて、アプリからは戻せない
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    TurnedOffInMacos,
    /// 組織のポリシーで決められていて、アプリからは変えられない（MSIX 版）
    #[cfg_attr(not(windows), allow(dead_code))]
    SetByPolicy,
}

impl From<String> for AutostartError {
    fn from(text: String) -> Self {
        Self::Os(text)
    }
}

/// ログに残す形
impl std::fmt::Display for AutostartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Os(text) => text,
            Self::TurnedOffInWindows => "turned off in Startup apps in Windows Settings",
            Self::TurnedOffInMacos => "turned off in Login Items in System Settings",
            Self::SetByPolicy => "set by policy",
        })
    }
}

impl AutostartError {
    /// 設定画面の行に出す文。理由を判別できたときだけ添える
    pub fn message(&self, lang: Lang) -> String {
        let reason = match self {
            Self::Os(_) => return Msg::SettingsAutostartFailed.text(lang).into(),
            Self::TurnedOffInWindows => lang.autostart_turned_off_in_windows(),
            Self::TurnedOffInMacos => lang.autostart_turned_off_in_macos(),
            Self::SetByPolicy => lang.autostart_set_by_policy(),
        };
        Msg::SettingsAutostartFailedReason.fmt(lang, &[("reason", &reason)])
    }
}

/// OS のログイン項目に触れてよいか。開発版は変えない。UI テストは OS の代わりを見るので、開発版でも動かす
pub(crate) fn manages_os(cx: &App) -> bool {
    !(cfg!(debug_assertions) && cx.global::<Hooks>().0.use_native_window())
}

pub fn settle(cx: &mut App, first_launch: bool) {
    if !manages_os(cx) {
        return;
    }
    let configured = cx.global::<Settings>().config.autostart;
    let registered = match cx.global_mut::<Hooks>().0.autostart() {
        Ok(value) => value,
        Err(error) => {
            log::warn!("couldn't read autostart: {error}");
            cx.global_mut::<Settings>().problems.autostart = Some(error.into());
            return;
        }
    };
    // 入れ直したときに OS が登録を戻していたら、利用者が切ったのではないので、初めての起動と同じく登録する
    let first_launch = first_launch
        || (configured && !registered && cx.global_mut::<Hooks>().0.autostart_was_reset());
    let result = match autostart_at_launch(configured, registered, first_launch) {
        AutostartAtLaunch::Register => cx.global_mut::<Hooks>().0.set_autostart(true),
        AutostartAtLaunch::Unregister => cx.global_mut::<Hooks>().0.set_autostart(false),
        AutostartAtLaunch::Refresh if !cx.global_mut::<Hooks>().0.autostart_is_current() => {
            log::info!("launch at login points elsewhere; registering this app again");
            cx.global_mut::<Hooks>().0.set_autostart(true)
        }
        AutostartAtLaunch::TurnOffSetting => {
            // macOS の確かめ (e2e/lib/macos.mjs の readAutostartOn) が、この行で利用者のログイン項目が効いていないと見分ける
            log::info!("launch at login was turned off outside Mawok; keeping it off");
            crate::settings::follow_autostart(cx, false);
            Ok(())
        }
        AutostartAtLaunch::TurnOnSetting => {
            log::info!("launch at login was turned on outside Mawok; keeping it on");
            crate::settings::follow_autostart(cx, true);
            Ok(())
        }
        _ => Ok(()),
    };
    report(result, "couldn't change autostart", cx);
}

/// ログイン項目を変えた結果を、設定の行とトレイの知らせに反映する。失敗は、`failure` を頭に付けてログに残す
pub(crate) fn report(result: Result<(), AutostartError>, failure: &str, cx: &mut App) {
    if let Err(error) = &result {
        log::warn!("{failure}: {error}");
    }
    cx.global_mut::<Settings>().problems.autostart = result.err();
    crate::tray::refresh(cx);
}

/// 設定ウィンドウを開いたか前面に出したときに、OS の側で切り替えられた分を設定と知らせに反映する。
/// 登録できなかったと知らせている間は、OS の側で直るまで、設定と知らせを変えない
pub fn follow_os(cx: &mut App) {
    if !manages_os(cx) {
        return;
    }
    let Ok(registered) = cx.global_mut::<Hooks>().0.autostart() else {
        return;
    };
    let state = cx.global_mut::<Settings>();
    let failed = state.problems.autostart.is_some();
    if (state.config.autostart == registered) != failed {
        return;
    }
    if failed {
        state.problems.autostart = None;
    } else {
        log::info!("launch at login was changed outside Mawok: {registered}");
        crate::settings::follow_autostart(cx, registered);
    }
    crate::tray::refresh(cx);
    crate::windows::notify_settings(cx);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{io, path::PathBuf};
    fn file() -> Result<PathBuf, String> {
        Ok(dirs::config_dir()
            .ok_or("no config directory")?
            .join("autostart/Mawok.desktop"))
    }
    fn value<'a>(content: &'a str, key: &str) -> Option<&'a str> {
        let mut in_entry = false;
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if in_entry
                && let Some((name, value)) = line.split_once('=')
                && name.trim_end() == key
            {
                return Some(value.trim_start());
            }
        }
        None
    }
    fn exec() -> Result<String, String> {
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        let path = path.to_str().ok_or("the executable path is not UTF-8")?;
        let path = path
            .strip_suffix(" (deleted)")
            .unwrap_or(path)
            .replace('%', "%%");
        if path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+%".contains(c))
        {
            return Ok(path);
        }
        let mut out = String::from("\"");
        for ch in path.chars() {
            match ch {
                '"' | '`' | '$' => {
                    out.push_str("\\\\");
                    out.push(ch);
                }
                '\\' => out.push_str("\\\\\\\\"),
                _ => out.push(ch),
            }
        }
        out.push('"');
        Ok(out)
    }
    fn read() -> Result<Option<String>, String> {
        match std::fs::read_to_string(file()?) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn enabled() -> Result<bool, String> {
        Ok(read()?.is_some_and(|s| {
            value(&s, "Hidden") != Some("true")
                && value(&s, "X-GNOME-Autostart-enabled") != Some("false")
        }))
    }
    pub fn current() -> bool {
        matches!((read(), exec()), (Ok(Some(content)), Ok(exec)) if value(&content, "Exec") == Some(exec.as_str()))
    }
    pub fn set(enabled: bool) -> Result<(), String> {
        let path = file()?;
        if enabled {
            std::fs::create_dir_all(path.parent().ok_or("no autostart directory")?)
                .map_err(|e| e.to_string())?;
            let text = format!(
                "[Desktop Entry]\nType=Application\nName=Mawok\nExec={}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                exec()?
            );
            std::fs::write(path, text).map_err(|e| e.to_string())
        } else {
            mawok_core::atomic_file::remove(&path).map_err(|e| e.to_string())
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::AutostartError;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    pub fn enabled() -> Result<bool, String> {
        Ok(unsafe { SMAppService::mainAppService().status() } == SMAppServiceStatus::Enabled)
    }
    pub fn current() -> bool {
        true
    }
    pub fn set(enabled: bool) -> Result<(), AutostartError> {
        let service = unsafe { SMAppService::mainAppService() };
        let status = unsafe { service.status() };
        if enabled {
            if status == SMAppServiceStatus::Enabled {
                return Ok(());
            }
            let registered = unsafe { service.registerAndReturnError() };
            // 利用者がシステム設定で切っていると、登録しても、そこで許可するまで効かない
            if unsafe { service.status() } == SMAppServiceStatus::RequiresApproval {
                unsafe { SMAppService::openSystemSettingsLoginItems() };
                return Err(AutostartError::TurnedOffInMacos);
            }
            Ok(registered.map_err(|e| e.to_string())?)
        } else {
            if status == SMAppServiceStatus::NotRegistered || status == SMAppServiceStatus::NotFound
            {
                return Ok(());
            }
            Ok(unsafe { service.unregisterAndReturnError() }.map_err(|e| e.to_string())?)
        }
    }
}
#[cfg(windows)]
mod windows {
    use super::AutostartError;
    use ::windows::{
        ApplicationModel::{StartupTask, StartupTaskState},
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
            System::Registry::{
                HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, REG_BINARY, REG_SZ,
                RRF_RT_ANY, RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegGetValueW,
                RegOpenKeyExW, RegSetValueExW,
            },
        },
        core::{PCWSTR, h, w},
    };
    const RUN: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run");
    const APPROVED: PCWSTR =
        w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    const NAME: PCWSTR = w!("Mawok");
    fn task() -> Result<StartupTask, String> {
        StartupTask::GetAsync(h!("Mawok"))
            .and_then(|v| v.join())
            .map_err(|e| e.to_string())
    }
    fn task_enabled(state: StartupTaskState) -> bool {
        state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
    }
    fn read(root: HKEY, path: PCWSTR) -> Result<Option<Vec<u8>>, String> {
        let mut size = 0u32;
        let status = unsafe {
            RegGetValueW(
                root,
                path,
                NAME,
                RRF_RT_ANY,
                None,
                None,
                Some(&raw mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(format!("registry read failed: {status:?}"));
        }
        let mut bytes = vec![0u8; size as usize];
        let status = unsafe {
            RegGetValueW(
                root,
                path,
                NAME,
                RRF_RT_ANY,
                None,
                Some(bytes.as_mut_ptr().cast()),
                Some(&raw mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("registry read failed: {status:?}"));
        }
        bytes.truncate(size as usize);
        Ok(Some(bytes))
    }
    pub fn enabled() -> Result<bool, String> {
        if mawok_core::package::packaged() {
            return task()?.State().map(task_enabled).map_err(|e| e.to_string());
        }
        let registered =
            read(HKEY_LOCAL_MACHINE, RUN)?.is_some() || read(HKEY_CURRENT_USER, RUN)?.is_some();
        if !registered {
            return Ok(false);
        }
        for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            if let Some(bytes) = read(root, APPROVED)?
                && bytes.len() >= 8
                && bytes[bytes.len() - 8..].iter().any(|b| *b != 0)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub fn current() -> bool {
        mawok_core::package::packaged()
    }
    /// 登録が、一度も頼んでいない状態か（MSIX 版）。利用者が Windows の設定で切ったときは `DisabledByUser` になる
    pub fn was_reset() -> bool {
        mawok_core::package::packaged()
            && task().is_ok_and(|task| {
                task.State()
                    .is_ok_and(|state| state == StartupTaskState::Disabled)
            })
    }
    pub fn set(enabled: bool) -> Result<(), AutostartError> {
        if mawok_core::package::packaged() {
            let task = task()?;
            if enabled {
                let state = task
                    .RequestEnableAsync()
                    .and_then(|v| v.join())
                    .map_err(|e| e.to_string())?;
                return if task_enabled(state) {
                    Ok(())
                } else if state == StartupTaskState::DisabledByUser {
                    let _ = crate::hooks::shell_open("ms-settings:startupapps");
                    Err(AutostartError::TurnedOffInWindows)
                } else if state == StartupTaskState::DisabledByPolicy {
                    Err(AutostartError::SetByPolicy)
                } else {
                    Err(format!("startup task was not enabled: {state:?}").into())
                };
            }
            task.Disable().map_err(|e| e.to_string())?;
            return if task.State().map_err(|e| e.to_string())? == StartupTaskState::EnabledByPolicy
            {
                Err(AutostartError::SetByPolicy)
            } else {
                Ok(())
            };
        }
        let mut key = HKEY::default();
        let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, RUN, &raw mut key) };
        if status != ERROR_SUCCESS {
            return Err(format!("registry open failed: {status:?}").into());
        }
        let status = if enabled {
            let path = std::env::current_exe().map_err(|e| e.to_string())?;
            // 空白を含む場所（利用者の名前など）でも1つのパスとして読まれるよう、引用符で囲む
            let text = format!("\"{}\"", path.display());
            let utf16: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let bytes: Vec<u8> = utf16.iter().flat_map(|c| c.to_le_bytes()).collect();
            unsafe { RegSetValueExW(key, NAME, None, REG_SZ, Some(&bytes)) }
        } else {
            unsafe { RegDeleteValueW(key, NAME) }
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status != ERROR_SUCCESS && !(status == ERROR_FILE_NOT_FOUND && !enabled) {
            return Err(format!("registry write failed: {status:?}").into());
        }
        if enabled {
            let mut approved = HKEY::default();
            let status = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    APPROVED,
                    None,
                    KEY_SET_VALUE,
                    &raw mut approved,
                )
            };
            if status == ERROR_SUCCESS {
                let status = unsafe {
                    RegSetValueExW(
                        approved,
                        NAME,
                        None,
                        REG_BINARY,
                        Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                    )
                };
                unsafe {
                    let _ = RegCloseKey(approved);
                }
                if status != ERROR_SUCCESS {
                    return Err(format!("startup approval write failed: {status:?}").into());
                }
            } else if status != ERROR_FILE_NOT_FOUND {
                return Err(format!("startup approval open failed: {status:?}").into());
            }
        }
        Ok(())
    }
}
#[cfg(target_os = "linux")]
use linux::set as set_login_item;
#[cfg(target_os = "linux")]
pub use linux::{current, enabled};
#[cfg(target_os = "macos")]
pub use macos::{current, enabled, set};
#[cfg(windows)]
pub use windows::{current, enabled, set, was_reset};

/// 入れ直しで OS が登録を戻すのは、Windows の MSIX 版だけ
#[cfg(not(windows))]
pub fn was_reset() -> bool {
    false
}

#[cfg(target_os = "linux")]
pub fn set(enabled: bool) -> Result<(), AutostartError> {
    Ok(set_login_item(enabled)?)
}
