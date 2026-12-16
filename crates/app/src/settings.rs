//! デバイス設定と保存先のファイルを読み、変更を保存する。
use std::path::PathBuf;

use gpui_kit::{App, Global};
use mawok_core::{
    config::{self, Config},
    device::{self, Device},
    draft_keys::Platform,
    launch,
    settings_files::{self, Unreachable},
};

use crate::paths::Paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigProblem {
    Unavailable(Unreachable),
    Unreadable(Vec<String>),
}

#[derive(Default)]
pub struct Problems {
    pub config: Option<ConfigProblem>,
    pub hotkey: bool,
    pub autostart: bool,
}

pub struct Settings {
    pub config: Config,
    pub problems: Problems,
    pub first_launch: bool,
    pub device: Device,
    pub device_path: PathBuf,
    pub directory: PathBuf,
    watch: Option<mawok_core::settings_watch::Watch>,
    /// 見失った保存先を見回っている間。見回りを重ねて始めない
    waiting: bool,
}

impl Global for Settings {}

impl Settings {
    pub fn load(paths: &Paths) -> Self {
        let device_path = paths.local_data.join(device::FILE_NAME);
        let missing = !device_path.exists();
        let mut device = device::load_or_recover(&device_path);
        let made = device::ensure_id(&mut device).unwrap_or_else(|error| {
            log::warn!("couldn't make the device id: {error}");
            false
        });
        let saved = !made || device::save(&device_path, &device).is_ok();
        let bookmarks = device
            .settings_dir
            .clone()
            .zip(device.settings_dir_bookmark.as_mut())
            .into_iter()
            .chain(
                device
                    .granted_folders
                    .iter_mut()
                    .map(|folder| (folder.path.clone(), &mut folder.bookmark)),
            );
        let mut renewed = false;
        for (path, bookmark) in bookmarks {
            match mawok_core::folder_access::restore(bookmark) {
                Ok(Some(next)) => {
                    *bookmark = next;
                    renewed = true;
                }
                Ok(None) => {}
                Err(error) => log::warn!("couldn't restore access to {}: {error}", path.display()),
            }
        }
        if renewed && let Err(error) = device::save(&device_path, &device) {
            log::warn!("couldn't save the renewed bookmarks: {error}");
        }
        let directory = device
            .settings_dir
            .clone()
            .unwrap_or_else(|| paths.config.clone());
        let unavailable =
            settings_files::unavailable_place(&directory, device.settings_dir.is_some());
        let loaded =
            settings_files::load_config(&directory, &os_name(), &device, &Config::default());
        let problem = unavailable.map(ConfigProblem::Unavailable).or_else(|| {
            (!loaded.unreadable.is_empty()).then_some(ConfigProblem::Unreadable(loaded.unreadable))
        });
        Self {
            config: loaded.config,
            problems: Problems {
                config: problem,
                ..Default::default()
            },
            first_launch: launch::is_first_launch(missing, saved),
            device,
            device_path,
            directory,
            watch: None,
            waiting: false,
        }
    }
}

/// 置き場が使える間は設定ファイルを監視し、通知は GPUI のスレッドへ送る。
pub fn watch(cx: &mut App) {
    if !cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        return;
    }
    let directory = cx.global::<Settings>().directory.clone();
    let sender = cx.global::<crate::Commands>().0.clone();
    let result = mawok_core::settings_watch::start(
        &directory,
        &directory.join(mawok_core::history_store::DIR_NAME),
        move |changed| {
            if changed.settings {
                let _ = sender.send_blocking(crate::Command::SettingsChanged);
            }
            if changed.history {
                let _ = sender.send_blocking(crate::Command::HistoryChanged);
            }
        },
    );
    match result {
        Ok(watch) => cx.global_mut::<Settings>().watch = Some(watch),
        Err(error) => log::warn!("couldn't watch the settings folder: {error}"),
    }
}

/// 外部の変更を読み、ホットキーと窓に適用できた項目を採用する。
pub fn reload(cx: &mut App) {
    if !check_folder(cx) {
        return;
    }
    let state = cx.global::<Settings>();
    let current = state.config.clone();
    let loaded = settings_files::load_config(&state.directory, &os_name(), &state.device, &current);
    let mut next = loaded.config;
    next.autostart = current.autostart;
    cx.global_mut::<Settings>().problems.config =
        (!loaded.unreadable.is_empty()).then_some(ConfigProblem::Unreadable(loaded.unreadable));
    if next.hotkey != current.hotkey
        && let Err(error) = crate::hotkey::replace_external(cx, &current.hotkey, &next.hotkey)
    {
        log::warn!("couldn't register the hotkey from the settings file: {error}");
        next.hotkey.clone_from(&current.hotkey);
        if mawok_core::draft_keys::check_hotkey(
            &next.text_window_keys,
            &next.hotkey,
            Platform::current(),
        )
        .is_err()
        {
            next.text_window_keys = current.text_window_keys.clone();
            next.yielded_draft_keys = current.yielded_draft_keys.clone();
        }
    }
    if next != current {
        log::info!("reloaded the settings changed outside the app");
    }
    let theme_changed = next.theme != current.theme;
    let top_changed = next.text_window_always_on_top != current.text_window_always_on_top;
    let size_changed = next.text_history_size != current.text_history_size;
    cx.global_mut::<Settings>().config = next;
    if size_changed {
        crate::history_file::resize(cx);
    }
    crate::draft::refresh(cx);
    if let Some(handle) = cx.global::<crate::draft::DraftState>().window {
        let _ = handle.update(cx, |_, window, cx| {
            if theme_changed {
                crate::draft::apply_theme(window, cx);
            }
            if top_changed && cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                let top = cx.global::<Settings>().config.text_window_always_on_top;
                crate::platform::set_topmost(window, top, cx);
            }
        });
    }
    crate::tray::refresh(cx);
    let state = cx.global::<Settings>();
    if state
        .watch
        .as_ref()
        .is_some_and(|watch| watch.targets_changed(&state.directory))
    {
        watch(cx);
    }
}

/// 見失った保存先が戻るまで、5 秒ごとに見回る。クラウドストレージのドライブは、ログインの後しばらくしてつながるため。
/// 見回るのは見失っている間だけにし、何もしていない間にアプリを起こさない
pub fn wait(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Settings>().waiting, true) {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            if cx.update(check_folder) {
                cx.update(|cx| cx.global_mut::<Settings>().waiting = false);
                break;
            }
        }
    })
    .detach();
}

/// 保存先が使えるかを調べる。見失ったら問題として出して見回りを始め、戻ったら読み直す。
pub fn check_folder(cx: &mut App) -> bool {
    if matches!(
        cx.global::<Settings>().problems.config,
        Some(ConfigProblem::Unavailable(_))
    ) {
        let state = cx.global_mut::<Settings>();
        let bookmarks = state
            .device
            .settings_dir
            .clone()
            .zip(state.device.settings_dir_bookmark.as_mut())
            .into_iter()
            .chain(
                state
                    .device
                    .granted_folders
                    .iter_mut()
                    .map(|folder| (folder.path.clone(), &mut folder.bookmark)),
            );
        let mut renewed = false;
        for (_, bookmark) in bookmarks {
            if let Ok(Some(next)) = mawok_core::folder_access::restore(bookmark) {
                *bookmark = next;
                renewed = true;
            }
        }
        if renewed && let Err(error) = device::save(&state.device_path, &state.device) {
            log::warn!("couldn't save the renewed bookmarks: {error}");
        }
    }
    let state = cx.global::<Settings>();
    let chosen = state.device.settings_dir.is_some();
    let was_unavailable = matches!(state.problems.config, Some(ConfigProblem::Unavailable(_)));
    let unavailable = settings_files::unavailable_place(&state.directory, chosen);
    if let Some(place) = unavailable {
        let problem = Some(ConfigProblem::Unavailable(place));
        if cx.global::<Settings>().problems.config != problem {
            let state = cx.global_mut::<Settings>();
            state.watch = None;
            state.problems.config = problem;
            crate::tray::refresh(cx);
        }
        wait(cx);
        return false;
    }
    if was_unavailable {
        log::info!("the settings folder is available again");
        cx.global_mut::<Settings>().problems.config = None;
        reload(cx);
        watch(cx);
        // 見失っている間に預かった履歴の操作を書く
        crate::history_file::flush(cx);
    }
    true
}

/// 画面の表示言語。設定で固定していなければ OS の言語に従う
pub fn lang(cx: &App) -> mawok_core::i18n::Lang {
    mawok_core::i18n::Lang::resolve(
        cx.global::<Settings>().config.language,
        mawok_core::i18n::Lang::system(),
    )
}

fn os_name() -> String {
    config::choice_name(&Platform::current())
}

/// 設定を変えて保存する。保存先に書けなければ何も変えずに Err を返す。保存先に書けてデバイス（ログイン時の起動）にだけ
/// 書けなかったときは、ほかの設定を反映したうえで Err を返すので、呼ぶ側は Err の後も `config` を読み直して画面に出す
pub fn update(cx: &mut App, change: impl FnOnce(&mut Config)) -> Result<(), String> {
    let state = cx.global_mut::<Settings>();
    let mut next = state.config.clone();
    change(&mut next);
    let top_changed = next.text_window_always_on_top != state.config.text_window_always_on_top;
    let theme_changed = next.theme != state.config.theme;
    let size_changed = next.text_history_size != state.config.text_history_size;
    let before = config::file_entries(&state.config);
    let after = config::file_entries(&next);
    if let Some(ConfigProblem::Unavailable(place)) = &state.problems.config {
        // 保存先が戻るまで書かない。デバイスの設定（ログイン時の起動）だけを変えたときは、保存先の設定は同じなので通す
        if before != after {
            let code = match place {
                Unreachable::Denied(_) => mawok_core::error_codes::SETTINGS_ACCESS_DENIED,
                Unreachable::Missing(_) => mawok_core::error_codes::SETTINGS_FOLDER_UNAVAILABLE,
            };
            return Err(code.into());
        }
    } else {
        settings_files::write(
            &state.directory,
            &os_name(),
            config::key::IN_FILES,
            settings_files::Scope::Changed(&before),
            &after,
        )?;
    }
    // デバイスの設定（ログイン時の起動）は、保存先への書き込みが通ってから書く。先に書くと、保存先に書けなかったときに
    // デバイスのファイルだけが新しい値になり、設定と食い違う
    // デバイスに書けなかったら、ログイン時の起動だけを元の値に戻し、保存先に書けたほかの設定は反映してから失敗を返す
    let autostart = (next.autostart != config::DEFAULT_AUTOSTART).then_some(next.autostart);
    let mut saved = Ok(());
    if state.device.autostart != autostart {
        let mut device = state.device.clone();
        device.autostart = autostart;
        match device::save(&state.device_path, &device) {
            Ok(()) => state.device = device,
            Err(error) => {
                next.autostart = state.config.autostart;
                saved = Err(error.to_string());
            }
        }
    }
    state.config = next;
    if size_changed {
        crate::history_file::resize(cx);
    }
    crate::draft::refresh(cx);
    if let Some(window) = cx.global::<crate::draft::DraftState>().window {
        let _ = window.update(cx, |_, window, cx| {
            if theme_changed {
                crate::draft::apply_theme(window, cx);
            }
            if top_changed && cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                let top = cx.global::<Settings>().config.text_window_always_on_top;
                crate::platform::set_topmost(window, top, cx);
            }
        });
    }
    crate::tray::refresh(cx);
    saved
}
