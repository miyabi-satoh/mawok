//! 同じプロファイルのプロセスが複数動かないよう、設定フォルダーのロックを保持する。
use gpui_kit::Global;
use std::{
    fs::{self, File, OpenOptions},
    path::Path,
};
pub struct InstanceLock {
    _file: File,
}
impl Global for InstanceLock {}
pub fn claim(dir: &Path) -> Result<Option<InstanceLock>, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("mawok.lock"))
        .map_err(|e| e.to_string())?;
    match file.try_lock() {
        Ok(()) => Ok(Some(InstanceLock { _file: file })),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(error)) => Err(error.to_string()),
    }
}
