//! UI テストが利用者の OS 状態を変えないよう、副作用をまとめる。
use gpui_kit::Global;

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
    fn autostart(&mut self) -> Result<bool, String> {
        Err("autostart is not implemented".into())
    }
    fn set_autostart(&mut self, _enabled: bool) -> Result<(), String> {
        Err("autostart is not implemented".into())
    }
    fn update_tray(&mut self) {}
    fn open_url(&mut self, _url: &str) -> Result<(), String> {
        Err("opening URLs is not implemented".into())
    }
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

pub struct Hooks(pub Box<dyn OsHooks>);
impl Global for Hooks {}

#[derive(Default)]
pub struct RealOs {
    clipboard: Option<arboard::Clipboard>,
    return_target: isize,
}

impl OsHooks for RealOs {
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
