//! 設定とログの OS ごとの置き場所。
use std::path::PathBuf;

/// Tauri 版と同じ識別子の下に、デバイス固有のファイルとログを置く。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config: PathBuf,
    pub local_data: PathBuf,
    pub logs: PathBuf,
}

impl Paths {
    pub fn resolve(identifier: &str) -> Option<Self> {
        let config = dirs::config_dir()?.join(identifier);
        let local_data = dirs::data_local_dir()?.join(identifier);
        #[cfg(target_os = "macos")]
        let logs = dirs::home_dir()?.join("Library/Logs").join(identifier);
        #[cfg(not(target_os = "macos"))]
        let logs = local_data.join("logs");
        Some(Self {
            config,
            local_data,
            logs,
        })
    }
}
