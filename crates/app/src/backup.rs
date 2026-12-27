//! デバイスの手元へ、設定のバックアップを一日ごとに残す。
use crate::{hooks::now_ms, settings::Settings};
use gpui_kit::App;
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// 設定のバックアップの置き場（デバイスの手元）
pub fn dir(cx: &App) -> PathBuf {
    let settings = cx.global::<Settings>();
    mawok_core::backup::dir_in(settings.device_path.parent().unwrap_or(Path::new("")))
}

fn now(cx: &App) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(now_ms(cx))
}

/// 今の設定をバックアップに書く。いちばん新しいバックアップと同じ中身なら書かずに false
pub fn write(cx: &App) -> io::Result<bool> {
    let entries = mawok_core::config::stored_entries(&cx.global::<Settings>().config);
    let written = mawok_core::backup::write(&dir(cx), &entries, now(cx))?;
    if let Some(name) = &written {
        log::info!("backed up settings to {name}");
    }
    Ok(written.is_some())
}

pub fn run_if_due(cx: &mut App) {
    let settings = cx.global::<Settings>();
    // 設定をまだ読めていない間は、既定の設定で動いているので残さない
    if settings.problems.folder_unavailable() || !settings.loaded() {
        return;
    }
    match mawok_core::backup::due(&dir(cx), now(cx)) {
        Ok(true) => {
            if let Err(error) = write(cx) {
                log::warn!("couldn't back up settings: {error}");
            }
        }
        Ok(false) => {}
        Err(error) => log::warn!("couldn't list settings backups: {error}"),
    }
}

pub fn start(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.update(run_if_due);
            cx.background_executor()
                .timer(Duration::from_secs(60 * 60))
                .await;
        }
    })
    .detach();
}
