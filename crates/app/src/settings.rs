//! デバイス設定と保存先のファイルを読み、変更を保存する。
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

use gpui_kit::{App, Global};
use mawok_core::{
    config::{self, Config},
    device::{self, Device},
    draft_keys::Platform,
    i18n::Lang,
    launch,
    settings_files::{self, Folder, Unreachable},
    settings_watch::{self, Seen},
};

use crate::{paths::Paths, storage};

/// 起動のときに、設定のファイルを読み終えるのを待つ上限。
/// ADR: 読めた設定で始めないと、ホットキーと表示言語がいったん既定になるので、クラウドストレージの保存先でふつうにかかる数秒は待つ。
/// 応えない保存先を待ち続けると、アプリが出てこない。過ぎたら「まだ読み込めない」として始め、読めたら入れる
const START_LIMIT: Duration = Duration::from_secs(5);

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

    /// 設定のファイルを今は読み出せない間か
    pub fn settings_not_read(&self) -> bool {
        matches!(self.config, Some(ConfigProblem::NotRead(_)))
    }

    /// 見回りを続ける間か。保存先を見失っているか、設定のファイルを今は読み出せない間
    fn needs_watching(&self) -> bool {
        self.folder_unavailable() || self.settings_not_read()
    }
}

pub struct Settings {
    /// 今の設定。画面から変えたら、保存先に書き終える前に入れる
    pub config: Config,
    /// 保存先に書いてある設定。`config` との差が、まだ書いていない変更
    saved: Config,
    saving: Saving,
    /// 設定（settings.toml）を一度でも読めたか。読めるまでは既定の設定で動いているので、履歴の件数などを当てにできない
    loaded: bool,
    /// 開いていない間に起きた、設定の保存の失敗の符号。次に設定ウィンドウを開いたときに出す
    pub save_error: Option<String>,
    /// 開いていない間に起きた、保存先を替えられなかった失敗の符号。`save_error` と同じ扱い
    pub folder_error: Option<String>,
    /// 保存先を裏で読み直している間
    reading: bool,
    /// 読み直すよう頼まれた。書き終えてから、または今の読み直しが終わってから行う
    read_wanted: bool,
    /// 保存先を替えている間。終わるまで、設定も履歴も書かない
    moving: bool,
    pub problems: Problems,
    pub first_launch: bool,
    pub device: Device,
    pub device_path: PathBuf,
    pub directory: PathBuf,
    /// 既定の保存先とログの置き場
    pub paths: Paths,
    watch: Option<mawok_core::settings_watch::Watch>,
    /// 見張りを始めている途中のものの数
    starting_watch: usize,
    /// 設定を読む直前の、ファイルの控え。見張りを始めるときに渡し、その間の変化を読み直す
    read_from: Seen,
    /// 見失った保存先を見回っている間。見回りを重ねて始めない
    waiting: bool,
}

impl Global for Settings {}

/// 保存先に書いた結果を受ける処理
type Saved = Box<dyn FnOnce(Result<(), &str>, &mut App)>;

/// 設定を保存先に書く処理の状態
#[derive(Default)]
struct Saving {
    running: bool,
    /// 次は、変えた項目だけでなくすべての項目を書く（バックアップから戻したとき）
    all: bool,
    /// 次に書いた結果を受ける処理
    then: Vec<Saved>,
    /// 今書いているものの `all` と `then`
    writing_all: bool,
    writing_then: Vec<Saved>,
}

/// 保存先から読んだもの
struct FolderRead {
    unavailable: Option<Unreachable>,
    /// 読む直前の控えと、読んだ設定。保存先が無ければ None
    loaded: Option<(Seen, settings_files::LoadedConfig)>,
    /// 見張るファイル（symlink なら先）
    targets: Vec<PathBuf>,
}

impl FolderRead {
    /// 設定（settings.toml）を読めたか。書き間違いで読めないものも、直して読めるまでは、履歴の件数などを当てにできない
    fn has_settings(&self) -> bool {
        self.loaded.as_ref().is_some_and(|(_, loaded)| {
            !loaded
                .not_read
                .iter()
                .chain(&loaded.unreadable)
                .any(|name| name == settings_files::SETTINGS)
        })
    }
}

/// 保存先を読む。つながらない保存先では返らないことがあるので、画面のスレッドで呼ばない
fn read_folder(folder: &Folder, device: &Device, fallback: &Config) -> FolderRead {
    let directory = &folder.path;
    let unavailable = folder.unavailable();
    if unavailable.is_some() {
        return FolderRead {
            unavailable,
            loaded: None,
            targets: Vec::new(),
        };
    }
    let read_from = seen(directory);
    let loaded = settings_files::load_config(directory, &os_name(), device, fallback);
    if !loaded.not_read.is_empty() {
        crate::platform::download_settings(directory);
    }
    FolderRead {
        unavailable,
        loaded: Some((read_from, loaded)),
        targets: settings_watch::targets(directory),
    }
}

/// 起動のときに保存先を読む。`START_LIMIT` を過ぎたら、待つのをやめて None
fn read_folder_at_start(folder: Folder, device: Device) -> Option<FolderRead> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(read_folder(&folder, &device, &Config::default()));
    });
    receive.recv_timeout(START_LIMIT).ok()
}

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
        let renewed = restore_bookmarks(&mut device, |path, error| {
            log::warn!("couldn't restore access to {}: {error}", path.display());
        });
        if renewed {
            save_bookmarks(&device_path, &device);
        }
        let directory = device
            .settings_dir
            .clone()
            .unwrap_or_else(|| paths.config.clone());
        let folder = Folder {
            path: directory.clone(),
            chosen: device.settings_dir.is_some(),
        };
        let read = read_folder_at_start(folder, device.clone());
        let loaded = read.as_ref().is_some_and(FolderRead::has_settings);
        let (read_from, config, problem) = match read {
            Some(FolderRead {
                loaded: Some((read_from, loaded)),
                ..
            }) => {
                let (config, problem) = ConfigProblem::of(loaded, None);
                (read_from, config, problem)
            }
            Some(FolderRead { unavailable, .. }) => (
                Seen::default(),
                default_config(&device),
                unavailable.map(ConfigProblem::Unavailable),
            ),
            None => {
                log::warn!("the settings folder doesn't respond; starting with the defaults");
                let files = settings_files::FILE_NAMES.map(str::to_owned).to_vec();
                (
                    Seen::default(),
                    default_config(&device),
                    Some(ConfigProblem::NotRead(files)),
                )
            }
        };
        Self {
            saved: config.clone(),
            saving: Saving::default(),
            loaded,
            save_error: None,
            folder_error: None,
            reading: false,
            read_wanted: false,
            moving: false,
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
            starting_watch: 0,
            read_from,
            waiting: false,
        }
    }

    /// 画面の表示言語。設定で固定していなければ OS の言語に従う
    pub fn lang(&self) -> Lang {
        Lang::resolve(self.config.language, Lang::system())
    }

    /// 今の保存先
    pub fn folder(&self) -> Folder {
        Folder {
            path: self.directory.clone(),
            chosen: self.device.settings_dir.is_some(),
        }
    }

    /// 保存先に書いてある設定
    pub fn saved(&self) -> &Config {
        &self.saved
    }

    /// 設定（settings.toml）を一度でも読めたか
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// 保存先を替えている間か
    pub fn moving(&self) -> bool {
        self.moving
    }

    fn has_unsaved(&self) -> bool {
        self.saving.all || config::file_entries(&self.saved) != config::file_entries(&self.config)
    }
}

/// 保存先の設定を読めないときに始める設定。ログイン時の起動は、デバイスの設定にある
fn default_config(device: &Device) -> Config {
    Config {
        autostart: device.autostart.unwrap_or(config::DEFAULT_AUTOSTART),
        ..Config::default()
    }
}

/// 選んだ保存先と許可したフォルダーを、ブックマークで読めるようにする。戻り値は、作り直されたブックマークがあるか
fn restore_bookmarks(device: &mut Device, failed: impl Fn(&Path, &str)) -> bool {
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
    renewed
}

fn save_bookmarks(device_path: &Path, device: &Device) {
    if let Err(error) = device::save(device_path, device) {
        log::warn!("couldn't save the renewed bookmarks: {error}");
    }
}

fn history_dir(directory: &Path) -> PathBuf {
    directory.join(mawok_core::history_store::DIR_NAME)
}

/// 保存先の設定と履歴のファイルの、今の控え
pub(crate) fn seen(directory: &Path) -> Seen {
    Seen::now(directory, &history_dir(directory))
}

/// 置き場が使える間は設定ファイルを監視し、通知は GPUI のスレッドへ送る。
pub fn watch(cx: &mut App) {
    if !cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        return;
    }
    let sender = cx.global::<crate::Commands>().0.clone();
    let state = cx.global_mut::<Settings>();
    state.starting_watch += 1;
    let directory = state.directory.clone();
    let folder = state.folder();
    let read_from = state.read_from.clone();
    let started = storage::run(cx, move || {
        // 見張りは履歴のフォルダーを作るので、外れたドライブの場所に作らない
        if folder.unavailable().is_some() {
            return None;
        }
        Some(settings_watch::start(
            &folder.path,
            &history_dir(&folder.path),
            read_from,
            move |changed| {
                if changed.settings {
                    let _ = sender.send_blocking(crate::Command::SettingsChanged);
                }
                if changed.history {
                    let _ = sender.send_blocking(crate::Command::HistoryChanged);
                }
            },
        ))
    });
    cx.spawn(async move |cx| {
        let result = started.await;
        cx.update(|cx| {
            let state = cx.global_mut::<Settings>();
            state.starting_watch -= 1;
            // 始める間に、保存先を替えたか見失った。そちらで始め直すので、これは手放して止める
            if state.directory != directory || state.problems.folder_unavailable() {
                return;
            }
            match result {
                Some(watch) => state.watch = Some(watch),
                // 見失ったことを画面に出し、戻るまで見回る
                None => reload(cx),
            }
        });
    })
    .detach();
}

/// 保存先を裏で読み直し、外部の変更と、保存先が無い・戻ったことを反映する
pub fn reload(cx: &mut App) {
    cx.global_mut::<Settings>().read_wanted = true;
    read(cx);
}

/// 頼まれた読み直しを始める。書いていない変更があれば、書き終えてから行う（書く前のファイルを読むと、変更が元に戻るため）
fn read(cx: &mut App) {
    if storage::quitting(cx) {
        return;
    }
    let state = cx.global_mut::<Settings>();
    if !state.read_wanted
        || state.reading
        || state.saving.running
        || state.moving
        || (state.has_unsaved() && !state.problems.folder_unavailable())
    {
        return;
    }
    state.read_wanted = false;
    state.reading = true;
    let directory = state.directory.clone();
    let folder = state.folder();
    let mut device = state.device.clone();
    let was_unavailable = state.problems.folder_unavailable();
    let current = state.config.clone();
    let reading = storage::run(cx, {
        let current = current.clone();
        move || {
            // 見回るたびに失敗するので、ログに出さない
            let renewed = was_unavailable && restore_bookmarks(&mut device, |_, _| {});
            let read = read_folder(&folder, &device, &current);
            (renewed.then_some(device), read)
        }
    });
    cx.spawn(async move |cx| {
        let (renewed, folder) = reading.await;
        cx.update(|cx| {
            let state = cx.global_mut::<Settings>();
            state.reading = false;
            if let Some(renewed) = renewed {
                if state.device.settings_dir == renewed.settings_dir {
                    state.device.settings_dir_bookmark = renewed.settings_dir_bookmark;
                }
                for folder in renewed.granted_folders {
                    state.device.grant(folder.path, folder.bookmark);
                }
                save_bookmarks(&state.device_path, &state.device);
            }
            // 読んでいる間に保存先を替えたか設定を変えたら、読んだ分は古いので入れず、読み直す
            if state.directory != directory || state.moving || state.config != current {
                state.read_wanted = true;
            } else {
                settle(cx, folder, was_unavailable);
            }
            read(cx);
        });
    })
    .detach();
}

/// 読んだ保存先の様子（`folder`）を入れる。見失ったら問題として出して見回りを始め、戻ったら読み直したものを入れる
fn settle(cx: &mut App, folder: FolderRead, was_unavailable: bool) {
    let has_settings = folder.has_settings();
    let Some((read_from, loaded)) = folder.loaded else {
        let problem = folder.unavailable.map(ConfigProblem::Unavailable);
        if cx.global::<Settings>().problems.config != problem {
            let state = cx.global_mut::<Settings>();
            state.watch = None;
            state.problems.config = problem;
            crate::tray::refresh(cx);
            crate::windows::notify_settings(cx);
        }
        wait(cx);
        return;
    };
    if was_unavailable {
        log::info!("the settings folder is available again");
        cx.global_mut::<Settings>().problems.config = None;
    }
    let state = cx.global_mut::<Settings>();
    // 書き間違いのまま起動したときも、直して初めて読めたら、預かった履歴の操作を書いて履歴を読む
    let was_not_read = state.problems.settings_not_read() || (has_settings && !state.loaded);
    state.loaded |= has_settings;
    reload_from(cx, read_from, loaded);
    let state = cx.global::<Settings>();
    let watched = match &state.watch {
        Some(watch) => !watch.targets_changed(&folder.targets),
        None => state.starting_watch > 0,
    };
    if was_unavailable || !watched {
        watch(cx);
    }
    if was_unavailable || was_not_read {
        // 読めない間に預かった履歴の操作を書き、ほかのデバイスの履歴と混ぜた履歴をテキストウィンドウに読み直す。
        // 起動したときに見失っていたら、それまでの履歴をまだ読んでいないため
        crate::history_file::merge_from_other_devices(cx);
    } else {
        crate::history_file::sync(cx);
    }
}

/// 読んだ設定（`loaded`。読む直前の控えが `read_from`）を入れる
fn reload_from(cx: &mut App, read_from: Seen, loaded: settings_files::LoadedConfig) {
    let state = cx.global_mut::<Settings>();
    state.read_from = read_from;
    let (next, problem) = ConfigProblem::of(loaded, state.problems.config.as_ref());
    if cx.global::<Settings>().problems.config != problem {
        cx.global_mut::<Settings>().problems.config = problem;
        crate::tray::refresh(cx);
    }
    if cx.global::<Settings>().problems.settings_not_read() {
        wait(cx);
    }
    if adopt_saved(cx, next, false) {
        log::info!("reloaded the settings changed outside the app");
        crate::windows::config_replaced(cx);
    }
}

/// 保存先に書いてある設定を、今の設定として入れる。`chosen` は `set_saved` と同じ。変わったかを返す
fn adopt_saved(cx: &mut App, mut next: Config, chosen: bool) -> bool {
    let current = cx.global::<Settings>().config.clone();
    // ログイン時の起動は保存先に無く、OS への登録に合わせた今の値を保つ
    next.autostart = current.autostart;
    keep_unregistrable_hotkey(cx, &mut next);
    let changed = next != current;
    apply(cx, next.clone());
    set_saved(cx, next, chosen);
    changed
}

/// これから入れる設定のホットキーを登録する。入れる前に当てるのは、登録できない値を入れると、設定と実際が食い違うため。
/// OS に断られたら、ホットキーと、そのために重なるキー操作を今の値のままにし、その項目名を返す
fn keep_unregistrable_hotkey(cx: &mut App, next: &mut Config) -> Vec<&'static str> {
    let current = cx.global::<Settings>().config.clone();
    let mut kept = Vec::new();
    if next.hotkey != current.hotkey
        && let Err(error) = crate::hotkey::replace_external(cx, &current.hotkey, &next.hotkey)
    {
        log::warn!("couldn't register the hotkey: {error}");
        kept.push(config::key::HOTKEY);
        if keep_current_hotkey(next, &current) {
            kept.push(config::key::TEXT_WINDOW_KEYS);
        }
    }
    kept
}

/// バックアップから戻した設定を入れ、すべての項目を保存先に書く。書いた結果と、登録できずに今の値のままにした項目名を
/// `then` に渡す。保存先が無いと分かっている間は、何も変えずに Err を渡す
pub(crate) fn replace_all(
    cx: &mut App,
    mut next: Config,
    then: impl FnOnce(Result<Vec<&'static str>, &str>, &mut App) + 'static,
) {
    if let Some(ConfigProblem::Unavailable(place)) = &cx.global::<Settings>().problems.config {
        let code = place.code();
        then(Err(code), cx);
        return;
    }
    let kept = keep_unregistrable_hotkey(cx, &mut next);
    let saving = &mut cx.global_mut::<Settings>().saving;
    saving.all = true;
    saving
        .then
        .push(Box::new(move |result, cx| then(result.map(|()| kept), cx)));
    apply(cx, next);
    save(cx);
}

/// 替えた保存先（`directory`）を今の保存先にする。`config` はそこに書いてある設定。そちらの設定を使うなら、`before` に
/// 替え始めたときの設定を渡す。`config` を今の設定に入れ、替えている間に変えた分を残す。`read_from` は、読む直前の控え
pub(crate) fn moved(
    cx: &mut App,
    directory: PathBuf,
    device: Device,
    config: Config,
    before: Option<Config>,
    read_from: Seen,
) {
    let state = cx.global_mut::<Settings>();
    state.device = device;
    state.directory = directory;
    state.problems.config = None;
    state.loaded = true;
    state.watch = None;
    state.moving = false;
    // 替えた先には、もう今の設定が書いてあるか、そちらの設定を使う。すべての項目を書くと、そちらの読めない行まで消す
    state.saving.all = false;
    state.read_from = read_from;
    watch(cx);
    if let Some(before) = before {
        adopt_with_changes(cx, config, |saved, current| {
            config::with_changes(saved, &before, current)
        });
    } else {
        // 今の設定を書いたので、入れ直さない。替えている間に変えた分は、この後に書く
        set_saved(cx, config, true);
        apply(cx, cx.global::<Settings>().config.clone());
    }
}

/// 保存先に書いてある設定を覚える。履歴の件数は、書き終えたここで当てる。`chosen` は、このデバイスで変えたとき
fn set_saved(cx: &mut App, saved: Config, chosen: bool) {
    let size = saved.text_history_size;
    let previous = std::mem::replace(&mut cx.global_mut::<Settings>().saved, saved);
    if previous.text_history_size != size {
        crate::history_file::resize(cx, chosen);
    }
}

/// 登録できなかったホットキーを入れず、今のホットキーのままにする。入れる設定のキー操作は、入れるはずだったホットキーと
/// 重ならないことしか確かめていないので、今のホットキーと重なるなら、キー操作も今のままにして true を返す
fn keep_current_hotkey(next: &mut Config, current: &Config) -> bool {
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
/// 見回るのは見失っている間だけにし、何もしていない間にアプリを起こさない
pub fn wait(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Settings>().waiting, true) {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let done = cx.update(|cx| {
                let state = cx.global_mut::<Settings>();
                let done = !state.problems.needs_watching();
                if done {
                    state.waiting = false;
                } else {
                    reload(cx);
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
    #[cfg(target_os = "macos")]
    crate::menu::update(cx);
}

/// 今の OS の名前。設定のファイルの、OS ごとに分ける欄に使う
pub(crate) fn os_name() -> String {
    config::choice_name(&Platform::current())
}

/// 設定をすべて保存先に書く。ファイルにある項目も、`config` の値に置き換える
pub(crate) fn write_all(directory: &Path, config: &Config) -> Result<(), String> {
    settings_files::write(
        directory,
        &os_name(),
        config::key::IN_FILES,
        settings_files::Scope::All,
        &config::file_entries(config),
    )
}

/// 設定を変えて保存する。すぐに反映し、保存先には裏で書く（docs/config.md「保存先を待たない」）。書けなければ元の値に戻し、
/// 設定画面に出す。保存先が無いと分かっている間は、何も変えずに Err を返す。デバイス（ログイン時の起動）に書けなかったときも
/// Err を返す
pub fn update(cx: &mut App, change: impl FnOnce(&mut Config)) -> Result<(), String> {
    update_then(cx, change, |_, _| {})
}

/// `update` と同じく変え、保存先に書いた結果を `then` に渡す。Err を返したときは呼ばない
pub fn update_then(
    cx: &mut App,
    change: impl FnOnce(&mut Config),
    then: impl FnOnce(Result<(), &str>, &mut App) + 'static,
) -> Result<(), String> {
    let state = cx.global_mut::<Settings>();
    let mut next = state.config.clone();
    change(&mut next);
    // 保存先が戻るまで書かない。デバイスの設定（ログイン時の起動）だけを変えたときは、保存先の設定は同じなので通す
    if let Some(ConfigProblem::Unavailable(place)) = &state.problems.config
        && config::file_entries(&state.config) != config::file_entries(&next)
    {
        return Err(place.code().into());
    }
    // デバイスに書けなかったら、ログイン時の起動だけを元の値に戻し、ほかの設定は反映してから失敗を返す
    let saved = save_autostart(state, next.autostart);
    if saved.is_err() {
        next.autostart = state.config.autostart;
    } else {
        state.saving.then.push(Box::new(then));
    }
    apply(cx, next);
    save(cx);
    saved
}

/// ログイン時の起動を、デバイスの設定に書く
fn save_autostart(state: &mut Settings, autostart: bool) -> Result<(), String> {
    let autostart = (autostart != config::DEFAULT_AUTOSTART).then_some(autostart);
    if state.device.autostart == autostart {
        return Ok(());
    }
    let mut device = state.device.clone();
    device.autostart = autostart;
    device::save(&state.device_path, &device).map_err(|error| error.to_string())?;
    state.device = device;
    Ok(())
}

/// OS の側で切り替えられたログイン時の起動に、設定を合わせる。デバイスにも書く。書かないと、Windows でアプリを入れ直したときに、
/// 前にオンにしていたとみて登録し直す
pub(crate) fn follow_autostart(cx: &mut App, registered: bool) {
    let state = cx.global_mut::<Settings>();
    state.config.autostart = registered;
    if let Err(error) = save_autostart(state, registered) {
        log::warn!("couldn't save launch at login: {error}");
    }
}

/// まだ書いていない変更を書く処理。`all` なら、すべての項目を書く
fn write_changes(state: &Settings, all: bool) -> impl FnOnce() -> Result<(), String> + use<> {
    let folder = state.folder();
    let (before, next) = (state.saved.clone(), state.config.clone());
    move || {
        // 外れたドライブの場所に、普通のフォルダーを作らない
        if let Some(place) = folder.unavailable() {
            return Err(place.code().into());
        }
        if all {
            return write_all(&folder.path, &next);
        }
        settings_files::write(
            &folder.path,
            &os_name(),
            config::key::IN_FILES,
            settings_files::Scope::Changed(&config::file_entries(&before)),
            &config::file_entries(&next),
        )
    }
}

/// まだ書いていない変更を裏で書く。1つずつ行い、書いている間に変えた分は、終わってからまとめて書く
fn save(cx: &mut App) {
    if storage::quitting(cx) {
        return;
    }
    let state = cx.global_mut::<Settings>();
    if state.saving.running || state.moving {
        return;
    }
    if !state.has_unsaved() {
        for then in std::mem::take(&mut state.saving.then) {
            then(Ok(()), cx);
        }
        read(cx);
        return;
    }
    state.saving.running = true;
    let all = std::mem::take(&mut state.saving.all);
    state.saving.writing_all = all;
    state.saving.writing_then = std::mem::take(&mut state.saving.then);
    let next = state.config.clone();
    let work = write_changes(state, all);
    let writing = storage::run(cx, work);
    cx.spawn(async move |cx| {
        let result = writing.await;
        cx.update(|cx| {
            let saving = &mut cx.global_mut::<Settings>().saving;
            saving.running = false;
            let mut then = std::mem::take(&mut saving.writing_then);
            match &result {
                Ok(()) => {
                    // すべての項目を書いたので、ファイルの設定は今の設定と同じ
                    cx.global_mut::<Settings>().loaded |= all;
                    set_saved(cx, next, true)
                }
                Err(code) => save_failed(cx, code, &next, all, &mut then),
            }
            for then in then {
                then(result.as_ref().map(|_| ()).map_err(String::as_str), cx);
            }
            save(cx);
        });
    })
    .detach();
}

/// 書けなかったので、書いてある設定に戻し、設定画面に出す。`tried` は書こうとした設定で、`then` はその結果を受ける処理。
/// 待つ間に変えた分は、1つのファイルだけが読めなかったのなら、ほかのファイルには書けるので残し、この後に書く。
/// 保存先に書けなかったのなら一緒に戻し、`then` にも加える
fn save_failed(cx: &mut App, code: &str, tried: &Config, all: bool, then: &mut Vec<Saved>) {
    use mawok_core::error_codes;
    log::warn!("couldn't save the settings: {code}");
    let state = cx.global_mut::<Settings>();
    let saved = state.saved.clone();
    let one_file = matches!(
        code,
        error_codes::SETTINGS_FILE_UNREADABLE | error_codes::SETTINGS_FILE_NOT_READ
    );
    if one_file && !all && !state.saving.all {
        adopt_with_changes(cx, saved, |saved, current| {
            config::with_changed_items(saved, tried, current)
        });
    } else {
        state.saving.all = false;
        then.append(&mut state.saving.then);
        adopt_saved(cx, saved, true);
    }
    crate::windows::save_failed(code, cx);
    if code == error_codes::SETTINGS_FOLDER_UNAVAILABLE
        || code == error_codes::SETTINGS_ACCESS_DENIED
    {
        reload(cx);
    }
}

/// 保存先に書いてある設定（`saved`）を入れ、待つ間に変えた分は、まだ書いていない変更として残す。`keep` は、入れた設定と
/// 入れる前の設定から、残した設定を決める
fn adopt_with_changes(cx: &mut App, saved: Config, keep: impl FnOnce(&Config, &Config) -> Config) {
    let current = cx.global::<Settings>().config.clone();
    adopt_saved(cx, saved, true);
    let adopted = &cx.global::<Settings>().config;
    let mut next = keep(adopted, &current);
    if next != *adopted {
        keep_unregistrable_hotkey(cx, &mut next);
        apply(cx, next);
    }
}

/// 終えるときに、まだ書いていない設定を書く処理
pub(crate) fn unsaved(cx: &App) -> Option<impl FnOnce() + Send + 'static + use<>> {
    let state = cx.global::<Settings>();
    // 途中の書き込みが先に書き終えていることがあるが、同じ中身は書かれない
    if state.problems.folder_unavailable() || !(state.saving.running || state.has_unsaved()) {
        return None;
    }
    let write = write_changes(state, state.saving.all);
    Some(move || {
        if let Err(error) = write() {
            log::warn!("couldn't save the settings before exiting: {error}");
        }
    })
}

/// 保存先を替え始める。`moved` か `finish_moving` を呼ぶまで、設定も履歴も書かない
pub(crate) fn start_moving(cx: &mut App) {
    let state = cx.global_mut::<Settings>();
    state.moving = true;
    state.folder_error = None;
}

/// 応えない保存先の読み書きを待つのをやめた。その結果はもう届かないので、途中の状態を始める前に戻す。替えられなければ、
/// `finish_moving` から書き直し、読み直す（見張りも、読み直したときに始め直す）。書いていた変更は `saved` との差に残っている
pub(crate) fn storage_abandoned(cx: &mut App) {
    let state = cx.global_mut::<Settings>();
    let reading = std::mem::take(&mut state.reading);
    let starting_watch = std::mem::take(&mut state.starting_watch) > 0;
    state.read_wanted |= reading || starting_watch;
    let saving = &mut state.saving;
    if std::mem::take(&mut saving.running) {
        saving.all |= saving.writing_all;
        let later = std::mem::take(&mut saving.then);
        saving.then = std::mem::take(&mut saving.writing_then);
        saving.then.extend(later);
    }
}

/// 保存先を替え終えた（やめた）。その間に変えた設定と、届いた履歴の操作を書く
pub(crate) fn finish_moving(cx: &mut App) {
    cx.global_mut::<Settings>().moving = false;
    save(cx);
    crate::history_file::sync(cx);
}

/// 設定を入れ、テキストウィンドウ・ほかの窓・トレイに反映する
pub fn apply(cx: &mut App, next: Config) {
    let previous = std::mem::replace(&mut cx.global_mut::<Settings>().config, next);
    let config = &cx.global::<Settings>().config;
    let top_changed = config.text_window_always_on_top != previous.text_window_always_on_top;
    let theme_changed = config.theme != previous.theme;
    let opacity_changed = config.text_window_opacity != previous.text_window_opacity;
    let language_changed = config.language != previous.language;
    if language_changed {
        apply_language(cx);
    }
    crate::draft::refresh(cx);
    if theme_changed {
        crate::draft::with_window(cx, crate::theme::apply);
    }
    if opacity_changed {
        crate::draft::apply_background(cx);
    }
    if top_changed {
        crate::draft::apply_topmost(cx);
    }
    if theme_changed || language_changed {
        crate::windows::refresh(cx);
    }
    crate::windows::notify_settings(cx);
    crate::tray::refresh(cx);
}
