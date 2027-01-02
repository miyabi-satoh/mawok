//! 設定画面の操作のうち、画面に触れないもの。
use std::path::{Path, PathBuf};

use gpui_kit::{App, Task};
use mawok_core::{
    backup, backup_restore,
    config::{self, Config},
    device,
    draft_keys::{self, DraftAction, Platform},
    error_codes, history_store,
    history_sync::{self, Queued},
    settings_files::{self, Folder, Unreachable},
    settings_watch::Seen,
};

use crate::{
    draft::DraftState,
    hooks::Hooks,
    settings::{self, Settings, os_name},
    storage,
};

/// 既定の保存先（OS 標準のアプリ設定フォルダー）
pub fn default_dir(cx: &App) -> PathBuf {
    cx.global::<Settings>().paths.config.clone()
}

/// ホットキーを変える。空文字で外す。止めていたホットキーは、成否にかかわらず設定に残ったキーで戻す
pub fn set_hotkey(cx: &mut App, accelerator: &str) -> Result<(), String> {
    log::info!("set hotkey: {accelerator}");
    let keys = cx.global::<Settings>().config.text_window_keys.clone();
    // テキストウィンドウの操作のキーと重なると、テキストウィンドウに届かなくなる。登録を試す前に断る
    if let Err(rejection) = draft_keys::check_hotkey(&keys, accelerator, Platform::current()) {
        crate::hotkey::resume(cx);
        return Err(rejection.code());
    }
    let result = crate::hotkey::change(cx, accelerator);
    crate::hotkey::resume(cx);
    result
}

/// テキストウィンドウの操作のキーを変える。断る理由があれば、その符号を返す
pub fn set_draft_key(cx: &mut App, action: DraftAction, key: &str) -> Result<(), String> {
    log::info!("set draft key: {} = {key:?}", action.name());
    let config = &cx.global::<Settings>().config;
    let key = draft_keys::check(
        &config.text_window_keys,
        &config.hotkey,
        action,
        key,
        Platform::current(),
    )
    .map_err(|rejection| rejection.code())?;
    settings::update(cx, |config| {
        *config.text_window_keys.get_mut(action) = key;
        // 割り当てを決めたので、黙って外した扱いをやめて、設定に書く
        config
            .yielded_draft_keys
            .retain(|yielded| *yielded != action);
    })
}

/// 履歴の件数を変える。ピン留めより少ない件数は断る（0 は履歴を使わない値なので通す）。0 にしたら履歴を消す
pub fn set_history_size(cx: &mut App, size: u16) -> Result<(), String> {
    log::info!("set draft history size: {size}");
    if size != 0 {
        let pinned = cx.global::<DraftState>().history.pinned_texts().len();
        history_store::validate_history_size(size, pinned)?;
    }
    settings::update(cx, |config| config.text_history_size = size)
}

/// 「履歴を削除...」。ピン留めした履歴は残す
pub fn clear_history(cx: &mut App) {
    log::info!("clear draft history");
    crate::history_file::clear(cx);
}

/// バックアップの一覧。新しい順に、戻すと今の設定から変わる所を添える（docs/config.md「バックアップ」）
pub fn backups(cx: &App) -> Result<Vec<backup_restore::Backup>, String> {
    let settings = cx.global::<Settings>();
    let current = &settings.config;
    let dir = crate::backup::dir(cx);
    let mut backups = Vec::new();
    for name in backup::names(&dir).map_err(|error| error.to_string())? {
        let backed_up = match read_backup(&dir, &name) {
            Ok(config) => config,
            Err(error) => {
                log::warn!("couldn't read settings backup {name}: {error}");
                continue;
            }
        };
        let restored = backup_restore::restore(current, settings.loaded(), &backed_up);
        backups.push(backup_restore::Backup {
            changes: backup_restore::differences(current, &restored, false),
            created_at: backup::created_ms(&name),
            name,
        });
    }
    Ok(backups)
}

fn read_backup(dir: &Path, name: &str) -> std::io::Result<Config> {
    let entries = backup::read(dir, name)?;
    Ok(config::from_entries(&entries).config)
}

/// 今の設定をバックアップに書く。いちばん新しいバックアップと同じ中身なら書かずに false
pub fn back_up_now(cx: &App) -> Result<bool, String> {
    log::info!("back up settings");
    if !knows_settings(cx) {
        return Err("the settings haven't been loaded".into());
    }
    crate::backup::write(cx).map_err(|error| error.to_string())
}

/// 今の設定が、保存先に書いてあるものか。読めていない間は既定の設定で動いているので、バックアップに残さない
fn knows_settings(cx: &App) -> bool {
    let settings = cx.global::<Settings>();
    settings.loaded() && !settings.problems.folder_unavailable()
}

/// 選んだバックアップの設定に戻す。戻す前の設定もバックアップに書くので、戻したことを戻せる。
/// 保存先に書いた結果を `then` に渡す。OS に断られて入れられなかった項目があれば BACKUP_RESTORE_PARTIAL を渡す（残りは入れてある）
pub fn restore_backup(
    cx: &mut App,
    name: &str,
    then: impl FnOnce(Result<(), &str>, &mut App) + 'static,
) {
    let next = match backup_to_restore(cx, name) {
        Ok(Some(next)) => next,
        Ok(None) => return then(Ok(()), cx),
        Err(error) => return then(Err(&error), cx),
    };
    settings::replace_all(cx, next, |result, cx| {
        // 書けずに元の設定に戻した。画面の一覧に戻す前の行が残っていると、次に直したときに保存される
        if result.is_err() {
            crate::windows::config_replaced(cx);
        }
        then(
            result.and_then(|kept| {
                if kept.is_empty() {
                    Ok(())
                } else {
                    Err(error_codes::BACKUP_RESTORE_PARTIAL)
                }
            }),
            cx,
        )
    });
    crate::hotkey::initialize(cx);
    crate::windows::config_replaced(cx);
}

/// バックアップから戻した設定。今の設定と同じなら None
fn backup_to_restore(cx: &App, name: &str) -> Result<Option<Config>, String> {
    if !backup::valid_name(name) {
        return Err("invalid backup name".into());
    }
    log::info!("restore settings backup {name}");
    let backed_up =
        read_backup(&crate::backup::dir(cx), name).map_err(|error| error.to_string())?;
    if knows_settings(cx) {
        back_up_now(cx)?;
    }
    let settings = cx.global::<Settings>();
    let current = &settings.config;
    let next = backup_restore::restore(current, settings.loaded(), &backed_up);
    Ok((next != *current).then_some(next))
}

/// 選んだフォルダー。保存先を替える前に、そちらの設定を使うかを聞くのに使う
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedDir {
    /// 保存先を替えるときに渡すパス。None は既定の保存先
    pub path: Option<PathBuf>,
    /// 画面に出すパス
    pub shown: String,
    /// そのフォルダーに設定のファイルがあるか
    pub has_settings: bool,
}

pub fn picked_dir(path: Option<PathBuf>, cx: &App) -> Task<PickedDir> {
    let dir = path.clone().unwrap_or_else(|| default_dir(cx));
    cx.background_executor().spawn(async move {
        // 確かめを出している間に、まだ落としていない iCloud のファイルを落とし始める
        crate::platform::download_settings(&dir);
        PickedDir {
            has_settings: settings_files::exists_in(&dir),
            shown: shown_path(&dir).display().to_string(),
            path,
        }
    })
}

/// 画面に出すパス。MSIX 版では、AppData の下に作ったファイルが回された先
pub fn shown_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    if let (Some(roaming), Some(local)) = (dirs::config_dir(), dirs::data_local_dir()) {
        return mawok_core::package::path_for_explorer(path.to_path_buf(), &roaming, &local);
    }
    path.to_path_buf()
}

/// 保存先を替える（docs/config.md「保存先」）。`path` が None なら既定に戻す。`use_existing` なら替えた先の設定を読んで使い、
/// でなければ今の設定を替えた先に書く（そちらの設定は上書きする）。このデバイスの履歴は、替えた先の履歴に混ぜて持っていく。
/// `bookmark` は、窓で選んだときに作ったブックマーク（macOS）。
/// 今の保存先が応えないときは、待つのをやめて替える。このデバイスの履歴は持っていけない
pub fn set_folder(
    cx: &mut App,
    path: Option<PathBuf>,
    use_existing: bool,
    bookmark: Option<String>,
) -> Task<Result<(), String>> {
    let next_dir = path.clone().unwrap_or_else(|| default_dir(cx));
    if !next_dir.is_absolute() {
        return Task::ready(Err("the settings folder must be an absolute path".into()));
    }
    if cx.global::<Settings>().moving() {
        return Task::ready(Err("the settings folder is already being changed".into()));
    }
    log::info!(
        "change the settings folder to {} (use existing: {use_existing})",
        next_dir.display()
    );
    settings::start_moving(cx);
    let before = cx.global::<Settings>().config.clone();
    cx.spawn(async move |cx| {
        let (turn, responds) = storage::turn_to_move(cx).await;
        let (queue, work) = cx.update(|cx| {
            let state = cx.global::<Settings>();
            let queue = crate::history_file::queued(cx);
            let loaded = state.loaded();
            let moving = MovingFolder {
                from: responds.then(|| state.folder()),
                to: next_dir.clone(),
                device: state.device.clone(),
                config: before.clone(),
                loaded,
                // 件数の設定を読めていなければ、替える前の履歴を既定の件数に縮めない
                history_size: if loaded {
                    state.saved().text_history_size
                } else {
                    config::MAX_DRAFT_HISTORY_SIZE
                } as usize,
                queue: queue.clone(),
                use_existing,
            };
            let work = storage::run_in(turn, cx, move || moving.run());
            (queue, work)
        });
        let result = work.await;
        cx.update(|cx| {
            let result = result.and_then(|moved| {
                // 終える処理が、替える前の保存先に残りを書き始めている。替えると、次の起動でその分が見えなくなる
                if storage::finished(cx) {
                    return Err("the app is quitting".into());
                }
                let state = cx.global::<Settings>();
                let mut device = state.device.clone();
                device.settings_dir_bookmark = match (&path, bookmark) {
                    (Some(_), Some(bookmark)) => Some(bookmark),
                    (Some(chosen), None) if device.settings_dir.as_ref() == Some(chosen) => {
                        device.settings_dir_bookmark
                    }
                    _ => None,
                };
                device.settings_dir = path;
                device::save(&state.device_path, &device).map_err(|error| error.to_string())?;
                // 移せなかったときは預かったままにし、替えた先に書く
                if moved.history_moved {
                    crate::history_file::written(cx, &queue);
                }
                settings::moved(
                    cx,
                    next_dir,
                    device,
                    moved.config,
                    use_existing.then_some(before),
                    moved.read_from,
                );
                crate::hotkey::initialize(cx);
                crate::history_file::reload_after_move(cx);
                crate::windows::config_replaced(cx);
                Ok(())
            });
            settings::finish_moving(cx);
            if let Err(error) = &result {
                log::warn!("couldn't change the settings folder: {error}");
            }
            result
        })
    })
}

/// 保存先を替えるときに、裏でするファイルの読み書き
struct MovingFolder {
    /// 替える前の保存先。応えなければ None
    from: Option<Folder>,
    to: PathBuf,
    device: device::Device,
    /// 替えた先に書く設定。替えた先の設定を使うなら、そちらに無い項目に使う
    config: Config,
    /// 今の設定を読めているか。読めていなければ `config` は既定の設定で、替えた先の設定を上書きしない
    loaded: bool,
    history_size: usize,
    /// まだ書いていない履歴の操作
    queue: Vec<Queued>,
    use_existing: bool,
}

struct MovedFolder {
    /// 替えた先に書いてある設定
    config: Config,
    /// 替えた先を読む直前の控え
    read_from: Seen,
    /// 預かった操作も含めて、履歴を替えた先に書けたか
    history_moved: bool,
}

impl MovingFolder {
    fn run(self) -> Result<MovedFolder, String> {
        let to = &self.to;
        // 先の無い symlink に書くと、普通のファイルに置き換えるので、替えない（docs/config.md「保存先」）
        if to.is_symlink() && !to.is_dir() {
            return Err(error_codes::SETTINGS_FOLDER_UNAVAILABLE.into());
        }
        if let Some(place) = settings_files::unreachable_link(to) {
            return Err(place.code().into());
        }
        if !self.loaded && !self.use_existing && settings_files::exists_in(to) {
            return Err(error_codes::SETTINGS_FILE_NOT_READ.into());
        }
        std::fs::create_dir_all(to).map_err(|error| error.to_string())?;
        let read_from = settings::seen(to);
        let config = if self.use_existing {
            let loaded = settings_files::load_config(to, &os_name(), &self.device, &self.config);
            if !loaded.not_read.is_empty() {
                crate::platform::download_settings(to);
                return Err(error_codes::SETTINGS_FILE_NOT_READ.into());
            }
            if !loaded.unreadable.is_empty() {
                return Err(error_codes::SETTINGS_FILE_UNREADABLE.into());
            }
            loaded.config
        } else {
            settings::write_all(to, &self.config)?;
            self.config.clone()
        };
        let moved = self.move_history(config.text_history_size as usize);
        if let Err(error) = &moved {
            log::warn!("couldn't move the draft history: {error}");
        }
        Ok(MovedFolder {
            config,
            read_from,
            history_moved: moved.is_ok(),
        })
    }

    /// 預かった操作を書いてから、混ぜた今の履歴を替えた先の自分のファイルに混ぜて書く
    fn move_history(&self, size: usize) -> Result<(), String> {
        let from = self
            .from
            .clone()
            .ok_or("the current settings folder doesn't respond")?;
        let (id, history_size, queue) = (
            self.device.id.clone(),
            self.history_size,
            self.queue.clone(),
        );
        // 替える前の保存先が応えなければ、そのスレッドは残して先へ進む
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let history = if from.unavailable().is_some() {
                Err("the current settings folder is unavailable".into())
            } else {
                let path = history_store::path_in(&from.path, &id);
                history_sync::sync(&path, history_size, &queue, false)
            };
            let _ = send.send(history);
        });
        let history = receive
            .recv_timeout(storage::MOVE_LIMIT)
            .map_err(|_| "the current settings folder doesn't respond")??;
        let to = history_store::path_in(&self.to, &self.device.id);
        let there = history_store::load(&to).map_err(|error| error.to_string())?;
        let merged = history_store::merge_moved(&history, &there).truncated(size);
        history_store::save(&to, &merged).map_err(|error| error.to_string())
    }
}

/// 保存先の、読むのを断られた先。あれば、許可を求めるフォルダーを選んでもらう（macOS のサンドボックス）
pub fn denied_target(folder: Folder, cx: &App) -> Task<Option<PathBuf>> {
    cx.background_executor().spawn(async move {
        match folder.unavailable() {
            Some(Unreachable::Denied(target)) => Some(target),
            _ => None,
        }
    })
}

/// 窓で許可されたフォルダーのブックマークを残す。作れない・残せないときは、今は読めるのでログにだけ出す
pub fn remember_granted_folder(cx: &mut App, folder: PathBuf) {
    let bookmark = match mawok_core::folder_access::bookmark(&folder) {
        Ok(Some(bookmark)) => bookmark,
        Ok(None) => return,
        Err(error) => {
            log::warn!("couldn't bookmark {}: {error}", folder.display());
            return;
        }
    };
    log::info!("granted access to {}", folder.display());
    let state = cx.global_mut::<Settings>();
    let mut updated = state.device.clone();
    updated.grant(folder, bookmark);
    match device::save(&state.device_path, &updated) {
        Ok(()) => state.device = updated,
        Err(error) => log::warn!("couldn't save the granted folder: {error}"),
    }
}

/// 設定の保存先を、Finder・エクスプローラーなどで開く。設定のファイルがあれば、それを選んだ状態にする
pub fn reveal_folder(cx: &mut App) -> Task<Result<(), String>> {
    let dir = cx.global::<Settings>().directory.clone();
    reveal_in(cx, dir, settings_files::SETTINGS)
}

fn reveal_in(cx: &mut App, dir: PathBuf, file_name: &'static str) -> Task<Result<(), String>> {
    let target = cx.background_executor().spawn(async move {
        let file = dir.join(file_name);
        if file.exists() { file } else { dir }
    });
    cx.spawn(async move |cx| {
        let target = target.await;
        cx.update(|cx| cx.global_mut::<Hooks>().0.reveal(&target))
    })
}

/// ログのファイルを開く。まだ書き出されていなければ、フォルダーを開く
pub fn reveal_log(cx: &mut App) -> Task<Result<(), String>> {
    let dir = cx.global::<Settings>().paths.logs.clone();
    reveal_in(cx, dir, crate::logging::FILE_NAME)
}
