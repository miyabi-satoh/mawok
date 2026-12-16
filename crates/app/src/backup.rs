//! デバイスの手元へ、設定のバックアップを一日ごとに残す。
use crate::{
    hooks::Hooks,
    settings::{ConfigProblem, Settings},
};
use gpui_kit::App;
use std::time::{Duration, UNIX_EPOCH};

pub fn run_if_due(cx: &mut App) {
    let settings = cx.global::<Settings>();
    if matches!(
        settings.problems.config,
        Some(ConfigProblem::Unavailable(_))
    ) {
        return;
    }
    let Some(local) = settings.device_path.parent() else {
        return;
    };
    let dir = mawok_core::backup::dir_in(local);
    let now = UNIX_EPOCH + Duration::from_millis(cx.global::<Hooks>().0.now_ms());
    match mawok_core::backup::due(&dir, now) {
        Ok(true) => {
            let entries = mawok_core::config::stored_entries(&settings.config);
            match mawok_core::backup::write(&dir, &entries, now) {
                Ok(Some(name)) => log::info!("backed up settings to {name}"),
                Ok(None) => {}
                Err(error) => log::warn!("couldn't back up settings: {error}"),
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
