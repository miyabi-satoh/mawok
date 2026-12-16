use gpui_kit::Global;

pub trait OsHooks {
    fn copy(&mut self, text: &str, conceal: bool) -> Result<(), String>;
    fn capture_return_target(&mut self);
    fn return_focus(&mut self);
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
    fn capture_return_target(&mut self) {}
    fn return_focus(&mut self) {}
}
