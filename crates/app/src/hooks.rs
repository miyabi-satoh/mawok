//! UI テストが利用者の OS 状態を変えないよう、副作用をまとめる。
use gpui_kit::Global;

#[derive(Clone)]
pub struct DesktopHotkey {
    pub trigger: String,
    pub keys: Option<String>,
    pub configurable: bool,
}

pub trait OsHooks {
    fn use_native_window(&self) -> bool {
        true
    }
    fn copy(&mut self, text: &str, conceal: bool) -> Result<(), String>;
    fn capture_return_target(&mut self);
    fn return_focus(&mut self) -> Box<dyn FnOnce()>;
    fn register_hotkey(&mut self, _key: &str) -> Result<(), String> {
        Err("hotkey is not implemented".into())
    }
    fn unregister_hotkey(&mut self, _key: &str) -> Result<(), String> {
        Err("hotkey is not implemented".into())
    }
    fn hotkey_registered(&self, _key: &str) -> bool {
        false
    }
    fn autostart(&mut self) -> Result<bool, String> {
        Err("autostart is not implemented".into())
    }
    fn set_autostart(&mut self, _enabled: bool) -> Result<(), String> {
        Err("autostart is not implemented".into())
    }
    fn autostart_is_current(&mut self) -> bool {
        false
    }
    /// ホットキーをデスクトップ（XDG の portal）が付けるか。そのときは Mawok からホットキーを変えられない
    fn hotkey_by_desktop(&self) -> bool {
        false
    }
    fn desktop_hotkey(&self) -> Option<DesktopHotkey> {
        None
    }
    fn configure_desktop_hotkey(&mut self) {}
    fn update_tray(&mut self) {}
    /// 部品（gpui-component）が自分で持つ文言（入力欄の右クリックのメニュー・色見本のタブなど）を、画面の表示言語にする。
    /// 部品の言語はプロセスに1つで、並べて動く UI テストどうしが変え合うので、ここに置く
    fn set_component_language(&mut self, lang: mawok_core::i18n::Lang) {
        set_component_language(lang);
    }
    fn open_url(&mut self, _url: &str) -> Result<(), String> {
        Err("opening URLs is not implemented".into())
    }
    /// Finder・エクスプローラー・ファイルマネージャーで、パスを選んだ状態にする
    fn reveal(&mut self, _path: &std::path::Path) -> Result<(), String> {
        Err("revealing files is not implemented".into())
    }
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

pub(crate) fn set_component_language(lang: mawok_core::i18n::Lang) {
    use mawok_core::i18n::Lang;
    gpui_kit::component::set_locale(match lang {
        Lang::Ja => "ja",
        Lang::En => "en",
    });
}

pub struct Hooks(pub Box<dyn OsHooks>);
impl Global for Hooks {}

#[derive(Default)]
pub struct RealOs {
    clipboard: Option<arboard::Clipboard>,
    return_target: isize,
    hotkeys: std::rc::Rc<std::cell::RefCell<Hotkeys>>,
}

#[derive(Default)]
struct Hotkeys {
    manager: Option<global_hotkey::GlobalHotKeyManager>,
    registered: std::collections::BTreeMap<String, global_hotkey::hotkey::HotKey>,
    #[cfg(target_os = "macos")]
    depth: usize,
    #[cfg(target_os = "macos")]
    paused: Option<(String, global_hotkey::hotkey::HotKey, u64)>,
    #[cfg(target_os = "macos")]
    generation: u64,
}

#[cfg(target_os = "macos")]
impl Hotkeys {
    fn pause_menu(&mut self) {
        self.depth += 1;
        if self.depth != 1 {
            return;
        }
        let Some((key, value)) = self.registered.iter().next().map(|(k, v)| (k.clone(), *v)) else {
            return;
        };
        if self
            .manager
            .as_ref()
            .is_some_and(|manager| manager.unregister(value).is_ok())
        {
            self.registered.remove(&key);
            self.paused = Some((key, value, self.generation));
        }
    }
    fn resume_menu(&mut self) -> bool {
        if self.depth == 0 {
            return true;
        }
        self.depth -= 1;
        if self.depth != 0 {
            return true;
        }
        let Some((key, value, generation)) = self.paused.take() else {
            return true;
        };
        if generation != self.generation {
            return true;
        }
        if self
            .manager
            .as_ref()
            .is_some_and(|manager| manager.register(value).is_ok())
        {
            self.registered.insert(key, value);
            true
        } else {
            false
        }
    }
}

impl RealOs {
    pub fn new(commands: gpui_kit::base::async_util::Sender<crate::Command>) -> Self {
        #[cfg(target_os = "linux")]
        let use_desktop = crate::hotkey::uses_portal();
        #[cfg(not(target_os = "linux"))]
        let use_desktop = false;
        let hotkeys = if use_desktop {
            None
        } else {
            global_hotkey::GlobalHotKeyManager::new()
                .map_err(|error| log::warn!("couldn't create hotkey manager: {error}"))
                .ok()
        };
        #[cfg(target_os = "macos")]
        let menu_commands = commands.clone();
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
            move |event: global_hotkey::GlobalHotKeyEvent| {
                if event.state == global_hotkey::HotKeyState::Pressed {
                    log::info!("hotkey pressed");
                    let _ = commands.send_blocking(crate::Command::Toggle);
                }
            },
        ));
        let hotkeys = std::rc::Rc::new(std::cell::RefCell::new(Hotkeys {
            manager: hotkeys,
            ..Default::default()
        }));
        #[cfg(target_os = "macos")]
        {
            let begin = hotkeys.clone();
            let end = hotkeys.clone();
            crate::menu_tracking::observe(
                move || begin.borrow_mut().pause_menu(),
                move || {
                    if !end.borrow_mut().resume_menu() {
                        let _ = menu_commands.send_blocking(crate::Command::HotkeyProblem);
                    }
                },
            );
        }
        Self {
            hotkeys,
            ..Default::default()
        }
    }
}

impl OsHooks for RealOs {
    #[cfg(target_os = "linux")]
    fn desktop_hotkey(&self) -> Option<DesktopHotkey> {
        crate::hotkey::uses_portal()
            .then(crate::portal::desktop_hotkey)
            .flatten()
    }
    #[cfg(target_os = "linux")]
    fn configure_desktop_hotkey(&mut self) {
        if crate::hotkey::uses_portal() {
            crate::portal::configure();
        }
    }
    fn hotkey_by_desktop(&self) -> bool {
        #[cfg(target_os = "linux")]
        return crate::hotkey::uses_portal();
        #[cfg(not(target_os = "linux"))]
        false
    }
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        let result = std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|mut child| {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            })
            .map_err(|error| error.to_string());
        // FIX: サンドボックスの版では、子の `open` が LaunchServices に頼めずに何も開かない。NSWorkspace に頼む
        #[cfg(target_os = "macos")]
        let result = {
            use objc2_app_kit::NSWorkspace;
            use objc2_foundation::{NSString, NSURL};
            match NSURL::URLWithString(&NSString::from_str(url)) {
                Some(target) if NSWorkspace::sharedWorkspace().openURL(&target) => Ok(()),
                _ => Err("couldn't open URL".into()),
            }
        };
        #[cfg(windows)]
        let result = {
            use ::windows::{
                Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
                core::{PCWSTR, w},
            };
            let text: Vec<u16> = url.encode_utf16().chain([0]).collect();
            let value = unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    PCWSTR(text.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
            if value.0 as isize <= 32 {
                Err("couldn't open URL".into())
            } else {
                Ok(())
            }
        };
        result
    }
    fn reveal(&mut self, path: &std::path::Path) -> Result<(), String> {
        reveal(path)
    }
    fn autostart(&mut self) -> Result<bool, String> {
        crate::autostart::enabled()
    }
    fn set_autostart(&mut self, enabled: bool) -> Result<(), String> {
        crate::autostart::set(enabled)
    }
    fn autostart_is_current(&mut self) -> bool {
        crate::autostart::current()
    }
    fn register_hotkey(&mut self, key: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if crate::hotkey::uses_portal() {
            return Ok(());
        }
        #[cfg(windows)]
        let key_for_layout = mawok_core::hotkey::for_current_layout(key)
            .ok_or_else(|| "key is unavailable in the current layout".to_string())?;
        #[cfg(not(windows))]
        let key_for_layout = key.to_string();
        let parsed = key_for_layout
            .parse::<global_hotkey::hotkey::HotKey>()
            .map_err(|error| error.to_string())?;
        let mut state = self.hotkeys.borrow_mut();
        if let Some(old) = state.registered.get(key).copied() {
            state
                .manager
                .as_ref()
                .ok_or_else(|| "hotkey manager is unavailable".to_string())?
                .unregister(old)
                .map_err(|error| error.to_string())?;
            state.registered.remove(key);
        }
        let manager = state
            .manager
            .as_ref()
            .ok_or_else(|| "hotkey manager is unavailable".to_string())?;
        manager
            .register(parsed)
            .map_err(|error| error.to_string())?;
        state.registered.insert(key.into(), parsed);
        #[cfg(target_os = "macos")]
        {
            state.generation += 1;
        }
        Ok(())
    }
    fn unregister_hotkey(&mut self, key: &str) -> Result<(), String> {
        let mut state = self.hotkeys.borrow_mut();
        #[cfg(target_os = "macos")]
        {
            state.generation += 1;
        }
        if let Some(parsed) = state.registered.get(key).copied() {
            state
                .manager
                .as_ref()
                .ok_or_else(|| "hotkey manager is unavailable".to_string())?
                .unregister(parsed)
                .map_err(|error| error.to_string())?;
            state.registered.remove(key);
        }
        Ok(())
    }
    fn hotkey_registered(&self, key: &str) -> bool {
        #[cfg(target_os = "linux")]
        if crate::hotkey::uses_portal() {
            return true;
        }
        #[cfg(windows)]
        {
            let current = mawok_core::hotkey::for_current_layout(key)
                .and_then(|value| value.parse::<global_hotkey::hotkey::HotKey>().ok());
            self.hotkeys.borrow().registered.get(key).copied() == current && current.is_some()
        }
        #[cfg(not(windows))]
        {
            self.hotkeys.borrow().registered.contains_key(key)
        }
    }
    fn copy(&mut self, text: &str, conceal: bool) -> Result<(), String> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
        }
        let set = self.clipboard.as_mut().expect("clipboard created").set();
        #[cfg(target_os = "linux")]
        let set = if conceal {
            use arboard::SetExtLinux;
            set.exclude_from_history()
        } else {
            set
        };
        #[cfg(target_os = "macos")]
        let set = if conceal {
            use arboard::SetExtApple;
            set.exclude_from_history()
        } else {
            set
        };
        #[cfg(windows)]
        let set = if conceal {
            use arboard::SetExtWindows;
            set.exclude_from_monitoring()
        } else {
            set
        };
        set.text(mawok_core::text::os_line_endings(text).as_ref())
            .map_err(|error| error.to_string())
    }
    fn capture_return_target(&mut self) {
        self.return_target = crate::platform::capture_return_target();
    }
    fn return_focus(&mut self) -> Box<dyn FnOnce()> {
        let target = self.return_target;
        Box::new(move || crate::platform::return_focus(target))
    }
}

#[cfg(not(target_os = "macos"))]
fn spawn_detached(command: &mut std::process::Command) -> Result<(), String> {
    command
        .spawn()
        .map(|mut child| {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
        .map_err(|error| error.to_string())
}

/// FIX: サンドボックスの版では、子の `open -R` が LaunchServices に頼めずに何も開かない。NSWorkspace に頼む
#[cfg(target_os = "macos")]
fn reveal(path: &std::path::Path) -> Result<(), String> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSArray, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    Ok(())
}

/// MSIX 版では、AppData の下に作ったファイルがパッケージごとの場所に回されるので、エクスプローラーには回された先を渡す
#[cfg(windows)]
fn reveal(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    let path = match (dirs::config_dir(), dirs::data_local_dir()) {
        (Some(roaming), Some(local)) => {
            mawok_core::package::path_for_explorer(path.to_path_buf(), &roaming, &local)
        }
        _ => path.to_path_buf(),
    };
    // FIX: explorer は /select, の後ろを引数の引用の決まりで読まないので、パスをそのまま続けて渡す
    let mut argument = std::ffi::OsString::from("/select,\"");
    argument.push(path.as_os_str());
    argument.push("\"");
    spawn_detached(std::process::Command::new("explorer.exe").raw_arg(argument))
}

/// freedesktop の FileManager1 で選んだ状態にする。対応するファイルマネージャーが無ければ、入っているフォルダーを開く
#[cfg(target_os = "linux")]
fn reveal(path: &std::path::Path) -> Result<(), String> {
    let uri = format!(
        "file://{}",
        path.to_string_lossy()
            .bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                    (byte as char).to_string()
                }
                other => format!("%{other:02X}"),
            })
            .collect::<String>()
    );
    let path = path.to_path_buf();
    // ADR: D-Bus の呼び出しは、ファイルマネージャーの起動を待つ間ブロックする。画面を止めないよう別のスレッドで呼ぶ。
    // そのため、ここでの失敗は画面に出さずログに残す
    std::thread::Builder::new()
        .name("reveal".into())
        .spawn(move || {
            let shown = zbus::blocking::Connection::session().and_then(|connection| {
                connection
                    .call_method(
                        Some("org.freedesktop.FileManager1"),
                        "/org/freedesktop/FileManager1",
                        Some("org.freedesktop.FileManager1"),
                        "ShowItems",
                        &(vec![uri.as_str()], ""),
                    )
                    .map(|_| ())
            });
            let Err(error) = shown else {
                return;
            };
            log::info!("FileManager1 is unavailable ({error}); opening the folder");
            let folder = if path.is_dir() {
                path.as_path()
            } else {
                path.parent().unwrap_or(&path)
            };
            if let Err(error) = spawn_detached(std::process::Command::new("xdg-open").arg(folder)) {
                log::warn!("couldn't open {}: {error}", folder.display());
            }
        })
        .map(|_| ())
        .map_err(|error| error.to_string())
}
