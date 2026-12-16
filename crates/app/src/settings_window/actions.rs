//! 設定画面の操作のうち、画面に触れないもの（キー・履歴・バックアップ・保存先）。Tauri 版のコマンド（src-tauri/src/lib.rs の
//! `set_hotkey`・`set_draft_history_size`・`restore_settings_backup`・`set_settings_dir` など）と同じ形にする。
use std::{
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use gpui_kit::App;
use mawok_core::{
    backup, backup_restore,
    config::{self, Config},
    device,
    draft_keys::{self, DraftAction, DraftKeys, Platform},
    error_codes, history_store,
    settings_files::{self, Unreachable},
};

use crate::{
    hooks::Hooks,
    settings::{self, ConfigProblem, Settings},
};

fn os_name() -> String {
    config::choice_name(&Platform::current())
}

/// 設定のバックアップの置き場（デバイスの手元。backup.rs と同じ）
pub fn backups_dir(cx: &App) -> PathBuf {
    let settings = cx.global::<Settings>();
    backup::dir_in(settings.device_path.parent().unwrap_or(Path::new("")))
}

/// 既定の保存先（OS 標準のアプリ設定フォルダー）
pub fn default_dir(cx: &App) -> PathBuf {
    cx.global::<Settings>().paths.config.clone()
}

/// 今の保存先が使えるか。使えない間は、設定を書かずに見回りが戻るのを待つ
fn folder_ready(cx: &mut App) -> bool {
    settings::check_folder(cx)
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

/// 操作のキーを既定に戻す。既定のキーがほかで使われていれば、戻さずに理由の符号を返す
pub fn reset_draft_key(cx: &mut App, action: DraftAction) -> Result<(), String> {
    let key = DraftKeys::default().get(action).to_string();
    set_draft_key(cx, action, &key)
}

/// 履歴の件数を変える。ピン留めより少ない件数は断る（0 は履歴を使わない値なので通す）。0 にしたら履歴を消す
pub fn set_history_size(cx: &mut App, size: u16) -> Result<(), String> {
    log::info!("set draft history size: {size}");
    let previous = cx.global::<Settings>().config.text_history_size;
    if size != 0 && folder_ready(cx) {
        let path = history_store::path_in(
            &cx.global::<Settings>().directory,
            &cx.global::<Settings>().device.id,
        );
        // 読めなければ断らない。履歴が読めないことで、件数の設定まで変えられなくしないため
        match history_store::load_merged(&path) {
            Ok(history) => {
                history_store::validate_history_size(size, history.pinned_texts().len())?
            }
            Err(error) => log::warn!("couldn't read draft history to count pins: {error}"),
        }
    }
    settings::update(cx, |config| config.text_history_size = size)?;
    if size == 0 && previous != 0 {
        // 履歴を使わなくしたので、ほかのデバイスの履歴も含めて見せなくする（docs/config.md「履歴」）
        crate::history_file::clear_file(cx, true);
    }
    Ok(())
}

/// 「履歴を削除…」。ピン留めした履歴は残す
pub fn clear_history(cx: &mut App) {
    log::info!("clear draft history");
    // 件数が 0 のデバイスで時刻を置くと、ほかのデバイスがその後に覚えた履歴まで消す（docs/config.md「履歴」）
    let asked = cx.global::<Settings>().config.text_history_size != 0;
    crate::history_file::clear_file(cx, asked);
    crate::history_file::cleared(cx);
}

/// バックアップの一覧。新しい順に、戻すと今の設定から変わる所を添える（docs/config.md「バックアップ」）
pub fn backups(cx: &App) -> Result<Vec<backup_restore::Backup>, String> {
    let current = cx.global::<Settings>().config.clone();
    let dir = backups_dir(cx);
    let mut backups = Vec::new();
    for name in backup::names(&dir).map_err(|error| error.to_string())? {
        let backed_up = match read_backup(&dir, &name) {
            Ok(config) => config,
            Err(error) => {
                log::warn!("couldn't read settings backup {name}: {error}");
                continue;
            }
        };
        let restored = backup_restore::restore(&current, &backed_up);
        backups.push(backup_restore::Backup {
            changes: backup_restore::differences(&current, &restored),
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
    let entries = config::stored_entries(&cx.global::<Settings>().config);
    let now = UNIX_EPOCH + Duration::from_millis(cx.global::<Hooks>().0.now_ms());
    let written =
        backup::write(&backups_dir(cx), &entries, now).map_err(|error| error.to_string())?;
    if let Some(name) = &written {
        log::info!("backed up settings to {name}");
    }
    Ok(written.is_some())
}

/// 選んだバックアップの設定に戻す。戻す前の設定もバックアップに書くので、戻したことを戻せる。
/// OS に断られて入れられなかった項目があれば BACKUP_RESTORE_PARTIAL を返す（残りは入れてある）
pub fn restore_backup(cx: &mut App, name: &str) -> Result<(), String> {
    if !backup::valid_name(name) {
        return Err("invalid backup name".into());
    }
    log::info!("restore settings backup {name}");
    let backed_up = read_backup(&backups_dir(cx), name).map_err(|error| error.to_string())?;
    back_up_now(cx)?;
    let current = cx.global::<Settings>().config.clone();
    let next = backup_restore::restore(&current, &backed_up);
    if next == current {
        return Ok(());
    }
    let rejected = adopt(cx, next, true)?;
    crate::windows::config_replaced(cx);
    if rejected.is_empty() {
        Ok(())
    } else {
        Err(error_codes::BACKUP_RESTORE_PARTIAL.into())
    }
}

/// 戻す設定・替えた保存先から読んだ設定を入れる。OS に断られて入れられなかった項目（最前面・ホットキー）は今の値のままにし、
/// その項目名を返す。`write` なら、入れた設定をすべて保存先に書く（Tauri 版の `adopt_config`）
pub fn adopt(cx: &mut App, mut next: Config, write: bool) -> Result<Vec<&'static str>, String> {
    let current = cx.global::<Settings>().config.clone();
    let mut rejected = Vec::new();
    // ホットキーは入れる前に当てる。当てられない値を入れると、設定と実際が食い違う
    if next.hotkey != current.hotkey
        && let Err(error) = crate::hotkey::replace_external(cx, &current.hotkey, &next.hotkey)
    {
        log::warn!("couldn't register the restored hotkey: {error}");
        next.hotkey.clone_from(&current.hotkey);
        rejected.push(config::key::HOTKEY);
        // 戻すキーは戻すホットキーと重ならないことしか確かめていない。元のホットキーと重なるなら、キーも入れない
        if draft_keys::check_hotkey(&next.text_window_keys, &next.hotkey, Platform::current())
            .is_err()
        {
            next.text_window_keys = current.text_window_keys.clone();
            next.yielded_draft_keys = current.yielded_draft_keys.clone();
            rejected.push(config::key::TEXT_WINDOW_KEYS);
        }
    }
    let saved = if write {
        let state = cx.global::<Settings>();
        if let Some(ConfigProblem::Unavailable(place)) = &state.problems.config {
            Err(match place {
                Unreachable::Denied(_) => error_codes::SETTINGS_ACCESS_DENIED,
                Unreachable::Missing(_) => error_codes::SETTINGS_FOLDER_UNAVAILABLE,
            }
            .to_string())
        } else {
            settings_files::write(
                &state.directory,
                &os_name(),
                config::key::IN_FILES,
                settings_files::Scope::All,
                &config::file_entries(&next),
            )
        }
    } else {
        Ok(())
    };
    if let Err(error) = saved {
        // 入れなかったので、先に当てたホットキーを設定に残る値へ戻す
        if next.hotkey != current.hotkey {
            let _ = crate::hotkey::replace_external(cx, &next.hotkey, &current.hotkey);
        }
        crate::hotkey::initialize(cx);
        return Err(error);
    }
    // 保存先には書いたので、残りの反映（窓・履歴の件数・トレイ）は設定を変えたときと同じ経路を通す。
    // 同じ中身を書き直さないよう、Changed の比べる元を書いた後の値にする
    let theme_or_language = next.theme != current.theme || next.language != current.language;
    let cleared = next.text_history_size == 0 && current.text_history_size != 0;
    settings::apply(cx, next);
    if cleared {
        crate::history_file::clear_file(cx, true);
    }
    if theme_or_language {
        crate::windows::refresh(cx);
    }
    crate::hotkey::initialize(cx);
    Ok(rejected)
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

pub fn picked_dir(path: Option<PathBuf>, cx: &App) -> PickedDir {
    let dir = path.clone().unwrap_or_else(|| default_dir(cx));
    PickedDir {
        has_settings: settings_files::exists_in(&dir),
        shown: shown_path(&dir).display().to_string(),
        path,
    }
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
/// `bookmark` は、窓で選んだときに作ったブックマーク（macOS）
pub fn set_folder(
    cx: &mut App,
    path: Option<PathBuf>,
    use_existing: bool,
    bookmark: Option<String>,
) -> Result<(), String> {
    let next_dir = path.clone().unwrap_or_else(|| default_dir(cx));
    if !next_dir.is_absolute() {
        return Err("the settings folder must be an absolute path".into());
    }
    // 先の無い symlink に書くと、普通のファイルに置き換えるので、替えない（docs/config.md「保存先」）
    if next_dir.is_symlink() && !next_dir.is_dir() {
        return Err(error_codes::SETTINGS_FOLDER_UNAVAILABLE.into());
    }
    match settings_files::unreachable_link(&next_dir) {
        Some(Unreachable::Missing(_)) => {
            return Err(error_codes::SETTINGS_FOLDER_UNAVAILABLE.into());
        }
        Some(Unreachable::Denied(_)) => return Err(error_codes::SETTINGS_ACCESS_DENIED.into()),
        None => {}
    }
    std::fs::create_dir_all(&next_dir).map_err(|error| error.to_string())?;
    log::info!(
        "change the settings folder to {} (use existing: {use_existing})",
        next_dir.display()
    );
    let state = cx.global::<Settings>();
    let current = state.config.clone();
    let device = state.device.clone();
    let adopted = if use_existing {
        let loaded = settings_files::load_config(&next_dir, &os_name(), &device, &current);
        if !loaded.unreadable.is_empty() {
            return Err(error_codes::SETTINGS_FILE_UNREADABLE.into());
        }
        let mut next = loaded.config;
        // ログイン時の起動は保存先に無く、OS への登録に合わせた今の値を保つ
        next.autostart = current.autostart;
        Some(next)
    } else {
        settings_files::write(
            &next_dir,
            &os_name(),
            config::key::IN_FILES,
            settings_files::Scope::All,
            &config::file_entries(&current),
        )?;
        None
    };
    // 履歴は、預かった操作を書いてから、混ぜた今の履歴を替えた先の自分のファイルに混ぜて書く
    crate::history_file::flush(cx);
    let old_history = history_store::path_in(&cx.global::<Settings>().directory, &device.id);
    let next_history = history_store::path_in(&next_dir, &device.id);
    match (
        history_store::load_merged(&old_history),
        history_store::load(&next_history),
    ) {
        (Ok(old), Ok(there)) => {
            let size = adopted
                .as_ref()
                .map_or(current.text_history_size, |next| next.text_history_size);
            let merged = history_store::merge(&old, &there).truncated(size as usize);
            if let Err(error) = history_store::save(&next_history, &merged) {
                log::warn!("couldn't move the draft history: {error}");
            }
        }
        (Err(error), _) | (_, Err(error)) => log::warn!("couldn't move the draft history: {error}"),
    }
    let settings_dir_bookmark = match (&path, bookmark) {
        (Some(_), Some(bookmark)) => Some(bookmark),
        (Some(chosen), None) if device.settings_dir.as_ref() == Some(chosen) => {
            device.settings_dir_bookmark.clone()
        }
        _ => None,
    };
    let updated = device::Device {
        settings_dir: path,
        settings_dir_bookmark,
        ..device
    };
    device::save(&cx.global::<Settings>().device_path, &updated)
        .map_err(|error| error.to_string())?;
    let state = cx.global_mut::<Settings>();
    state.device = updated;
    state.directory = next_dir;
    state.problems.config = None;
    settings::watch(cx);
    crate::history_file::flush(cx);
    if let Some(next) = adopted {
        let rejected = adopt(cx, next, false)?;
        if !rejected.is_empty() {
            log::warn!("kept the current value of: {}", rejected.join(", "));
        }
    }
    crate::history_file::reload_after_move(cx);
    crate::windows::config_replaced(cx);
    crate::tray::refresh(cx);
    Ok(())
}

/// 選んだフォルダーが、読みたい先を含むか（macOS のサンドボックスで、symlink の先の許可を求めるとき）
pub fn denied_target(dir: &Path, chosen: bool) -> Option<PathBuf> {
    match settings_files::unavailable_place(dir, chosen) {
        Some(Unreachable::Denied(target)) => Some(target),
        _ => None,
    }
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

/// 許可した後に、今の保存先が読めるようになったら読み直す
pub fn access_granted(cx: &mut App) {
    if settings::check_folder(cx) {
        crate::windows::config_replaced(cx);
    }
}

/// 設定の保存先を、Finder・エクスプローラーなどで開く。設定のファイルがあれば、それを選んだ状態にする
pub fn reveal_folder(cx: &mut App) -> Result<(), String> {
    let dir = cx.global::<Settings>().directory.clone();
    let file = dir.join(settings_files::SETTINGS);
    let target = if file.exists() { file } else { dir };
    cx.global_mut::<Hooks>().0.reveal(&target)
}

/// ログのファイルを開く。まだ書き出されていなければ、フォルダーを開く
pub fn reveal_log(cx: &mut App) -> Result<(), String> {
    let dir = cx.global::<Settings>().paths.logs.clone();
    let file = dir.join(crate::logging::FILE_NAME);
    let target = if file.exists() { file } else { dir };
    cx.global_mut::<Hooks>().0.reveal(&target)
}
