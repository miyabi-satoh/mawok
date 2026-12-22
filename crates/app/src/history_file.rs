//! テキストの履歴をディスクと読み書きする（docs/config.md「履歴」）。
use std::{path::PathBuf, time::SystemTime};

use gpui_kit::{App, Global};
use mawok_core::history_store::{self, History, HistoryOp, LoadError};

use crate::{draft::DraftState, hooks::now_ms, settings::Settings};

/// 保存先が見つからない間に預かった操作と、それを受けた時刻。現れたら、届いた順に書く
#[derive(Default)]
pub struct Pending {
    ops: Vec<(HistoryOp, u64)>,
    /// 件数が 0 のときや「履歴を削除...」で消した時刻。保存先が無い間に消したら、現れたときに書く
    cleared_at: Option<u64>,
}
impl Global for Pending {}

fn path(cx: &App) -> PathBuf {
    let settings = cx.global::<Settings>();
    history_store::path_in(&settings.directory, &settings.device.id)
}

fn size(cx: &App) -> usize {
    cx.global::<Settings>().config.text_history_size as usize
}

fn folder_ready(cx: &App) -> bool {
    !cx.global::<Settings>().problems.folder_unavailable()
}

/// 起動したときに、保存した履歴をテキストウィンドウの履歴へ読む。件数が 0 なら、読まずに保存した履歴を消す
pub fn start(cx: &mut App) {
    cx.set_global(Pending::default());
    let size = size(cx);
    cx.global_mut::<DraftState>().history.resize(size);
    if size == 0 {
        clear_file(cx, false);
        return;
    }
    if let Some(history) = read(cx) {
        cx.global_mut::<DraftState>()
            .history
            .load(history.texts(), history.pinned_texts());
    }
}

/// 混ぜた履歴を読む。壊れたファイルは写して退ける。読めなければ None
fn read(cx: &App) -> Option<History> {
    if !folder_ready(cx) {
        return None;
    }
    let path = path(cx);
    match history_store::load_merged(&path) {
        Ok(history) => {
            let history = history.truncated(size(cx));
            log::info!("loaded draft history: {} entries", history.entries.len());
            Some(history)
        }
        Err(error) => {
            log::warn!("couldn't read draft history: {error}");
            match error {
                LoadError::Invalid(_) => set_aside(&path),
                // まだ落としていない iCloud のファイルなら落とし始める。落ちたら、見張りが混ぜて読み直す
                LoadError::Io(_) => {
                    crate::platform::download_settings(&cx.global::<Settings>().directory);
                }
            }
            None
        }
    }
}

fn set_aside(path: &std::path::Path) {
    match history_store::set_aside(path, SystemTime::now()) {
        Ok(Some(backup)) => log::info!(
            "set aside the unreadable draft history to {}",
            backup.display()
        ),
        Ok(None) => {}
        Err(error) => log::warn!("couldn't set aside the unreadable draft history: {error}"),
    }
}

/// テキストウィンドウで行った履歴の操作（覚えた・消した・ピン留め）を保存する。
/// 画面の一覧そのものは書かず、ほかのデバイスの履歴と混ぜた今の履歴に操作を当てて書く
pub fn save(cx: &mut App) {
    let at = now_ms(cx);
    let ops = cx.global_mut::<DraftState>().history.take_ops();
    cx.global_mut::<Pending>()
        .ops
        .extend(ops.into_iter().map(|op| (op, at)));
    flush(cx);
}

/// 預かった消去と操作を書く。保存先が無い間は預かったままにする
pub fn flush(cx: &mut App) {
    if !folder_ready(cx) {
        return;
    }
    if let Some(at) = cx.global_mut::<Pending>().cleared_at.take()
        && let Err(error) = clear_at(cx, true, at, true)
    {
        log::warn!("couldn't clear draft history: {error}");
        let pending = cx.global_mut::<Pending>();
        pending.cleared_at = Some(pending.cleared_at.map_or(at, |newer| newer.max(at)));
        return;
    }
    let ops = std::mem::take(&mut cx.global_mut::<Pending>().ops);
    if ops.is_empty() {
        return;
    }
    if let Err(error) = write(cx, &ops) {
        log::warn!("couldn't save draft history: {error}");
        cx.global_mut::<Pending>().ops.splice(0..0, ops);
    }
}

fn write(cx: &App, ops: &[(HistoryOp, u64)]) -> Result<(), String> {
    let path = path(cx);
    let size = size(cx);
    // 読めなかったファイルを空の履歴として書くと、その履歴が届いた分に置き換わる。壊れたファイルは写して退けてから書き、
    // 読めないだけ（一時的なエラー）なら書かない
    let merged = match history_store::load_merged(&path) {
        Ok(history) => history,
        Err(LoadError::Invalid(problem)) => {
            log::warn!("couldn't read draft history before saving: {problem}");
            history_store::set_aside(&path, SystemTime::now())
                .map_err(|error| error.to_string())?;
            History::default()
        }
        Err(error) => return Err(error.to_string()),
    }
    .truncated(size);
    let next = ops
        .iter()
        .fold(merged.clone(), |history, (op, at)| history.apply(op, *at))
        .truncated(size);
    // 変わっていなければ書かない。保存先を同期していると、書くたびにほかのデバイスへ送られるため
    if next == merged {
        return Ok(());
    }
    log::info!("saving draft history: {} entries", next.entries.len());
    history_store::save(&path, &next).map_err(|error| error.to_string())
}

/// 履歴を消し、消した時刻を置く。`always` が false なら、消す履歴があるときだけ置く（件数が 0 のデバイスが起動のたびに
/// 時刻を置くと、ほかのデバイスがその後に覚えた履歴まで消すため。docs/config.md「履歴」）
pub fn clear_file(cx: &mut App, always: bool) {
    let at = now_ms(cx);
    if !folder_ready(cx) {
        let pending = cx.global_mut::<Pending>();
        // 消す前に届いた操作は、消した履歴に当てるものなので書かない
        pending.ops.clear();
        if always {
            pending.cleared_at = Some(at);
        }
        return;
    }
    if let Err(error) = clear_at(cx, always, at, false) {
        log::warn!("couldn't clear draft history: {error}");
    }
}

/// `own_only` は、保存先が無い間に消した分を後から書くとき。消した時刻を、このデバイスのファイルの履歴とだけ比べる
fn clear_at(cx: &App, always: bool, at: u64, own_only: bool) -> Result<(), String> {
    let path = path(cx);
    let loaded = if own_only {
        history_store::load(&path)
    } else {
        history_store::load_merged(&path)
    };
    if !always && matches!(&loaded, Ok(history) if history.entries.is_empty()) {
        return Ok(());
    }
    let mut history = loaded.unwrap_or_default();
    if size(cx) == 0 {
        history.pinned.clear();
    }
    history_store::save(&path, &history.cleared(at)).map_err(|error| error.to_string())?;
    log::info!("cleared draft history");
    Ok(())
}

/// 履歴の件数が変わった。テキストウィンドウの履歴を縮め、0 にしたら保存した履歴も消す
pub fn resize(cx: &mut App) {
    let size = size(cx);
    let resized = cx.global_mut::<DraftState>().history.resize(size);
    if size == 0 {
        clear_file(cx, false);
    } else if resized {
        save(cx);
    }
    crate::draft::refresh(cx);
}

/// 「履歴を削除…」で消した。テキストウィンドウの履歴を消し、残ったピン留めを、消した後のファイルから読み直す
pub fn cleared(cx: &mut App) {
    cx.global_mut::<DraftState>().history.clear();
    if let Some(history) = read(cx) {
        cx.global_mut::<DraftState>()
            .history
            .load(history.texts(), history.pinned_texts());
    }
    crate::draft::refresh(cx);
}

/// 保存先を替えた。替えた先の、混ぜて書いた履歴をテキストウィンドウに読み直す
pub fn reload_after_move(cx: &mut App) {
    if size(cx) == 0 {
        return;
    }
    if let Some(history) = read(cx) {
        reload(cx, &history);
    }
}

/// ほかのデバイスの履歴のファイルが変わったか、見失った保存先が戻った。混ぜた履歴を自分のファイルにも入れ、
/// テキストウィンドウの履歴を読み直す
pub fn merge_from_other_devices(cx: &mut App) {
    if !folder_ready(cx) || size(cx) == 0 {
        return;
    }
    flush(cx);
    // ほかのデバイスの、まだ落としていない iCloud のファイルは、混ぜるときに読み飛ばすので、落とし始める
    crate::platform::download_settings(&cx.global::<Settings>().directory);
    let path = path(cx);
    let (own, merged) = match (
        history_store::load(&path),
        history_store::load_merged(&path),
    ) {
        (Ok(own), Ok(merged)) => (own, merged.truncated(size(cx))),
        (Err(error), _) | (_, Err(error)) => {
            log::warn!("couldn't read draft history after a change: {error}");
            return;
        }
    };
    if merged != own {
        if let Err(error) = history_store::save(&path, &merged) {
            log::warn!("couldn't save the merged draft history: {error}");
            return;
        }
        log::info!(
            "merged draft history of the other devices: {} entries",
            merged.entries.len()
        );
    }
    // 自分のファイルが変わらなくても、テキストウィンドウの履歴は古いことがある（起動したときに保存先を見失っていて、
    // 履歴を読んでいない・見失っている間にほかのデバイスが足した）。テキストウィンドウの履歴と比べて読み直す
    let state = &cx.global::<DraftState>().history;
    let pinned = merged.pinned_texts();
    let texts = merged.texts();
    let pins_differ = texts
        .iter()
        .any(|text| state.is_pinned(text) != pinned.contains(text));
    if state.entries() != texts || pins_differ {
        reload(cx, &merged);
    }
}

/// 読み直した履歴を入れる。たどっている途中なら、たどり終えるまで今の並びを保つ（DraftHistory::finish_reload）
fn reload(cx: &mut App, history: &History) {
    let state = cx.global_mut::<DraftState>();
    state.history.begin_reload();
    if state
        .history
        .finish_reload(history.texts(), history.pinned_texts())
    {
        save(cx);
    }
    crate::draft::refresh(cx);
}
