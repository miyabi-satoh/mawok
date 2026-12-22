//! デバイス設定と保存先のファイルを読み、変更を保存する。
use std::path::{Path, PathBuf};

use gpui_kit::{App, Global};
use mawok_core::{
    config::{self, Config},
    device::{self, Device},
    draft_keys::Platform,
    i18n::Lang,
    launch,
    settings_files::{self, Unreachable},
    settings_watch::{self, Seen},
};

use crate::paths::Paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigProblem {
    Unavailable(Unreachable),
    /// 中身を読めない（書き間違い）設定のファイル。直して保存すると、見張りが読み直す
    Unreadable(Vec<String>),
    /// 今は読み出せない設定のファイル（クラウドストレージがまだ落としていない など）。中身は変わらずに読めるように
    /// なることがあるので、読めるまで 5 秒ごとに読み直す
    NotRead(Vec<String>),
}

impl ConfigProblem {
    /// 読んだ設定のファイルの問題。今は読み出せないものを先に出す。読み直して残った書き間違いは、その後に出す。
    /// 今は読み出せないファイルは 5 秒ごとに読み直すので、その理由は、問題が変わったとき（`previous` と違うとき）だけログに出す
    fn of(loaded: settings_files::LoadedConfig, previous: Option<&Self>) -> (Config, Option<Self>) {
        let problem = if !loaded.not_read.is_empty() {
            Some(Self::NotRead(loaded.not_read))
        } else if !loaded.unreadable.is_empty() {
            Some(Self::Unreadable(loaded.unreadable))
        } else {
            None
        };
        if problem.as_ref() != previous {
            for error in &loaded.not_read_errors {
                log::warn!("couldn't load the settings file {error}");
            }
        }
        (loaded.config, problem)
    }
}

#[derive(Default)]
pub struct Problems {
    pub config: Option<ConfigProblem>,
    pub hotkey: bool,
    pub autostart: Option<crate::autostart::AutostartError>,
}

impl Problems {
    /// 保存先が見つからないか、読む許可が無い間か
    pub fn folder_unavailable(&self) -> bool {
        matches!(self.config, Some(ConfigProblem::Unavailable(_)))
    }

    /// 見回りを続ける間か。保存先を見失っているか、設定のファイルを今は読み出せない間
    fn needs_watching(&self) -> bool {
        matches!(
            self.config,
            Some(ConfigProblem::Unavailable(_) | ConfigProblem::NotRead(_))
        )
    }
}

pub struct Settings {
    pub config: Config,
    pub problems: Problems,
    pub first_launch: bool,
    pub device: Device,
    pub device_path: PathBuf,
    pub directory: PathBuf,
    /// 既定の保存先とログの置き場
    pub paths: Paths,
    watch: Option<mawok_core::settings_watch::Watch>,
    /// 設定を読む直前の、ファイルの控え。見張りを始めるときに渡し、その間の変化を読み直す
    read_from: Seen,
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
        restore_bookmarks(&mut device, &device_path, |path, error| {
            log::warn!("couldn't restore access to {}: {error}", path.display());
        });
        let directory = device
            .settings_dir
            .clone()
            .unwrap_or_else(|| paths.config.clone());
        let unavailable =
            settings_files::unavailable_place(&directory, device.settings_dir.is_some());
        let read_from = seen(&directory);
        let (config, file_problem) = ConfigProblem::of(
            settings_files::load_config(&directory, &os_name(), &device, &Config::default()),
            None,
        );
        let problem = unavailable.map(ConfigProblem::Unavailable).or(file_problem);
        Self {
            config,
            problems: Problems {
                config: problem,
                ..Default::default()
            },
            first_launch: launch::is_first_launch(missing, saved),
            device,
            device_path,
            directory,
            paths: paths.clone(),
            watch: None,
            read_from,
            waiting: false,
        }
    }

    /// 画面の表示言語。設定で固定していなければ OS の言語に従う
    pub fn lang(&self) -> Lang {
        Lang::resolve(self.config.language, Lang::system())
    }
}

/// 選んだ保存先と許可したフォルダーを、ブックマークで読めるようにする。作り直されたブックマークは保存する
fn restore_bookmarks(device: &mut Device, device_path: &Path, failed: impl Fn(&Path, &str)) {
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
            Err(error) => failed(&path, &error),
        }
    }
    if renewed && let Err(error) = device::save(device_path, device) {
        log::warn!("couldn't save the renewed bookmarks: {error}");
    }
}

/// 保存先の設定と履歴のファイルの、今の控え
pub fn seen(directory: &Path) -> Seen {
    Seen::now(
        directory,
        &directory.join(mawok_core::history_store::DIR_NAME),
    )
}

/// 読む直前の控え（`seen`）を覚える
pub fn reading_from(cx: &mut App, seen: Seen) {
    cx.global_mut::<Settings>().read_from = seen;
}

/// 置き場が使える間は設定ファイルを監視し、通知は GPUI のスレッドへ送る。
pub fn watch(cx: &mut App) {
    if !cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        return;
    }
    let directory = cx.global::<Settings>().directory.clone();
    let sender = cx.global::<crate::Commands>().0.clone();
    let result = settings_watch::start(
        &directory,
        &directory.join(mawok_core::history_store::DIR_NAME),
        cx.global::<Settings>().read_from.clone(),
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
    let read_from = seen(&cx.global::<Settings>().directory);
    let state = cx.global::<Settings>();
    let loaded =
        settings_files::load_config(&state.directory, &os_name(), &state.device, &state.config);
    if !loaded.not_read.is_empty() {
        crate::platform::download_settings(&cx.global::<Settings>().directory);
    }
    reload_from(cx, read_from, loaded);
}

/// 読んだ設定（`loaded`。読む直前の控えが `read_from`）を入れる
fn reload_from(cx: &mut App, read_from: Seen, loaded: settings_files::LoadedConfig) {
    reading_from(cx, read_from);
    let state = cx.global::<Settings>();
    let current = state.config.clone();
    let (mut next, problem) = ConfigProblem::of(loaded, state.problems.config.as_ref());
    next.autostart = current.autostart;
    let not_read = matches!(problem, Some(ConfigProblem::NotRead(_)));
    if cx.global::<Settings>().problems.config != problem {
        cx.global_mut::<Settings>().problems.config = problem;
        crate::tray::refresh(cx);
    }
    if not_read {
        wait(cx);
    }
    if next.hotkey != current.hotkey
        && let Err(error) = crate::hotkey::replace_external(cx, &current.hotkey, &next.hotkey)
    {
        log::warn!("couldn't register the hotkey from the settings file: {error}");
        keep_current_hotkey(&mut next, &current);
    }
    let changed = next != current;
    if changed {
        log::info!("reloaded the settings changed outside the app");
    }
    apply(cx, next);
    if changed {
        crate::windows::config_replaced(cx);
    }
    let state = cx.global::<Settings>();
    if state
        .watch
        .as_ref()
        .is_some_and(|watch| watch.targets_changed(&state.directory))
    {
        watch(cx);
    }
}

/// 登録できなかったホットキーを入れず、今のホットキーのままにする。入れる設定のキー操作は、入れるはずだったホットキーと
/// 重ならないことしか確かめていないので、今のホットキーと重なるなら、キー操作も今のままにして true を返す
pub(crate) fn keep_current_hotkey(next: &mut Config, current: &Config) -> bool {
    next.hotkey.clone_from(&current.hotkey);
    let overlaps = mawok_core::draft_keys::check_hotkey(
        &next.text_window_keys,
        &next.hotkey,
        Platform::current(),
    )
    .is_err();
    if overlaps {
        next.text_window_keys = current.text_window_keys.clone();
        next.yielded_draft_keys = current.yielded_draft_keys.clone();
    }
    overlaps
}

/// 見失った保存先が戻るまで、または今は読み出せない設定のファイルを読めるまで、5 秒ごとに見回る。クラウドストレージの
/// ドライブは、ログインの後しばらくしてつながり、オンラインだけのファイルは、そのアプリが動き出すまで読み出せないため。
/// 見回るのは見失っている間だけにし、何もしていない間にアプリを起こさない。保存先を調べるのは裏のスレッドで行う。
/// つながらないネットワークのフォルダーは、OS が諦めるまで返らず、画面のスレッドで調べると、その間アプリが固まるため
pub fn wait(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Settings>().waiting, true) {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            let (directory, chosen, mut device, device_path, was_unavailable, current, not_read) =
                cx.update(|cx| {
                    let state = cx.global::<Settings>();
                    (
                        state.directory.clone(),
                        state.device.settings_dir.is_some(),
                        state.device.clone(),
                        state.device_path.clone(),
                        state.problems.folder_unavailable(),
                        state.config.clone(),
                        matches!(state.problems.config, Some(ConfigProblem::NotRead(_))),
                    )
                });
            let looked = directory.clone();
            let snapshot = current.clone();
            let (device, unavailable, loaded) = cx
                .background_executor()
                .spawn(async move {
                    if was_unavailable {
                        // 見回るたびに失敗するので、ログに出さない
                        restore_bookmarks(&mut device, &device_path, |_, _| {});
                    }
                    let unavailable = settings_files::unavailable_place(&looked, chosen);
                    // 今は読み出せないファイルを読み直すのも、ここで行う。同じく、つながらないと返らないため
                    let loaded = (not_read && unavailable.is_none()).then(|| {
                        crate::platform::download_settings(&looked);
                        let read_from = seen(&looked);
                        let loaded =
                            settings_files::load_config(&looked, &os_name(), &device, &current);
                        (read_from, loaded)
                    });
                    (device, unavailable, loaded)
                })
                .await;
            let done = cx.update(|cx| {
                // 調べている間に保存先を替えたら、替えた先をもう一度調べる
                if cx.global::<Settings>().directory != directory {
                    return false;
                }
                if was_unavailable {
                    let state = cx.global_mut::<Settings>();
                    state.device.settings_dir_bookmark = device.settings_dir_bookmark;
                    state.device.granted_folders = device.granted_folders;
                }
                // 読んでいる間に画面から設定を変えたら、読んだ分は古いので入れず、次の回に読み直す
                if settle(cx, unavailable, was_unavailable)
                    && let Some((read_from, loaded)) = loaded
                    && cx.global::<Settings>().config == snapshot
                    && matches!(
                        cx.global::<Settings>().problems.config,
                        Some(ConfigProblem::NotRead(_))
                    )
                {
                    reload_from(cx, read_from, loaded);
                }
                let done = !cx.global::<Settings>().problems.needs_watching();
                if done {
                    cx.global_mut::<Settings>().waiting = false;
                }
                done
            });
            if done {
                break;
            }
        }
    })
    .detach();
}

/// 保存先が使えるかを調べる。見失ったら問題として出して見回りを始め、戻ったら読み直す。
pub fn check_folder(cx: &mut App) -> bool {
    let was_unavailable = cx.global::<Settings>().problems.folder_unavailable();
    if was_unavailable {
        let state = cx.global_mut::<Settings>();
        // 見回るたびに失敗するので、ログに出さない
        restore_bookmarks(&mut state.device, &state.device_path, |_, _| {});
    }
    let state = cx.global::<Settings>();
    let chosen = state.device.settings_dir.is_some();
    let unavailable = settings_files::unavailable_place(&state.directory, chosen);
    settle(cx, unavailable, was_unavailable)
}

/// 調べた保存先の様子（`unavailable`）を入れる。見失ったら問題として出して見回りを始め、戻ったら読み直す。使えるかを返す
fn settle(cx: &mut App, unavailable: Option<Unreachable>, was_unavailable: bool) -> bool {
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
        // 見失っている間に預かった履歴の操作を書き、ほかのデバイスの履歴と混ぜた履歴をテキストウィンドウに読み直す。
        // 起動したときに見失っていたら、それまでの履歴をまだ読んでいないため
        crate::history_file::flush(cx);
        crate::history_file::merge_from_other_devices(cx);
    }
    true
}

/// 画面の表示言語。設定で固定していなければ OS の言語に従う
pub fn lang(cx: &App) -> Lang {
    cx.global::<Settings>().lang()
}

/// 部品の文言を、画面の表示言語に合わせる
pub fn apply_language(cx: &mut App) {
    let lang = lang(cx);
    cx.global_mut::<crate::hooks::Hooks>()
        .0
        .set_component_language(lang);
}

/// 今の OS の名前。設定のファイルの、OS ごとに分ける欄に使う
pub(crate) fn os_name() -> String {
    config::choice_name(&Platform::current())
}

/// 設定を変えて保存する。保存先に書けなければ何も変えずに Err を返す。保存先に書けてデバイス（ログイン時の起動）にだけ
/// 書けなかったときは、ほかの設定を反映したうえで Err を返すので、呼ぶ側は Err の後も `config` を読み直して画面に出す
pub fn update(cx: &mut App, change: impl FnOnce(&mut Config)) -> Result<(), String> {
    let state = cx.global_mut::<Settings>();
    let mut next = state.config.clone();
    change(&mut next);
    let before = config::file_entries(&state.config);
    let after = config::file_entries(&next);
    if let Some(ConfigProblem::Unavailable(place)) = &state.problems.config {
        // 保存先が戻るまで書かない。デバイスの設定（ログイン時の起動）だけを変えたときは、保存先の設定は同じなので通す
        if before != after {
            return Err(place.code().into());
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
    let previous = std::mem::replace(&mut state.config, next);
    applied(cx, &previous);
    saved
}

/// 書き終えた設定（またはファイルから読んだ設定）を入れ、テキストウィンドウ・ほかの窓・トレイに反映する
pub fn apply(cx: &mut App, next: Config) {
    let previous = std::mem::replace(&mut cx.global_mut::<Settings>().config, next);
    applied(cx, &previous);
}

fn applied(cx: &mut App, previous: &Config) {
    let config = &cx.global::<Settings>().config;
    let top_changed = config.text_window_always_on_top != previous.text_window_always_on_top;
    let theme_changed = config.theme != previous.theme;
    let transparency_changed =
        (config.draft_background_alpha() < 1.) != (previous.draft_background_alpha() < 1.);
    let size_changed = config.text_history_size != previous.text_history_size;
    let language_changed = config.language != previous.language;
    if size_changed {
        crate::history_file::resize(cx);
    }
    if language_changed {
        apply_language(cx);
    }
    crate::draft::refresh(cx);
    if let Some(window) = cx.global::<crate::draft::DraftState>().window {
        let _ = window.update(cx, |_, window, cx| {
            if theme_changed {
                crate::theme::apply(window, cx);
            }
            if transparency_changed {
                window.set_background_appearance(crate::draft::background_appearance(cx));
            }
            if top_changed && cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                let top = cx.global::<Settings>().config.text_window_always_on_top;
                crate::platform::set_topmost(window, top, cx);
            }
        });
    }
    if theme_changed || language_changed {
        crate::windows::refresh(cx);
    }
    crate::windows::notify_settings(cx);
    crate::tray::refresh(cx);
}
