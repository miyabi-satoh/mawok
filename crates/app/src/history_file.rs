//! テキストの履歴をディスクと読み書きする（docs/config.md「履歴」）。保存先には裏で書き、画面は待たない
//! （docs/config.md「保存先を待たない」）。
use std::{collections::HashSet, path::PathBuf, time::Instant};

use gpui_kit::{App, Global};
use mawok_core::{
    history_store::{self, History},
    history_sync::{self, Change, Queued},
    settings_files,
};

use crate::{draft::DraftState, hooks::now_ms, settings::Settings, storage};

/// まだ保存先に書いていない操作と、保存先とのやり取りの途中の状態
#[derive(Default)]
pub struct Pending {
    /// 届いた順。書き終えるまで残し、同じものをデバイスの手元の控えにも置く
    queue: Vec<Queued>,
    next_id: u64,
    /// 裏で読み書きしている間
    running: bool,
    wanted: Wanted,
}
impl Global for Pending {}

/// 操作を書くほかに、保存先に頼むこと
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Wanted {
    #[default]
    Nothing,
    /// 履歴を読む
    Read,
    /// 読んで、ほかのデバイスの履歴を自分のファイルにも入れる
    Merge,
}

/// このデバイスの履歴のファイル
pub(crate) fn path(cx: &App) -> PathBuf {
    let settings = cx.global::<Settings>();
    history_store::path_in(&settings.directory, &settings.device.id)
}

/// まだ書いていない操作の控え（デバイスの手元）
fn queue_path(cx: &App) -> PathBuf {
    cx.global::<Settings>()
        .device_path
        .with_file_name(history_sync::FILE_NAME)
}

/// 履歴の件数。保存先に書き終えた設定で決める。書けずに元の件数に戻ったときに、履歴だけが減っていることがないようにするため
fn size(cx: &App) -> usize {
    cx.global::<Settings>().saved().text_history_size as usize
}

/// 起動したときに、前の起動で書けずに残った操作を引き継ぎ、保存した履歴を読む。件数が 0 なら、読まずに保存した履歴を消す
pub fn start(cx: &mut App) {
    let queue = history_sync::load(&queue_path(cx)).unwrap_or_else(|error| {
        log::warn!("couldn't read the unsaved draft history: {error}");
        Vec::new()
    });
    if !queue.is_empty() {
        log::info!("took over {} unsaved draft history changes", queue.len());
    }
    let queue: Vec<Queued> = (0..)
        .zip(queue)
        .map(|(id, queued)| Queued { id, ..queued })
        .collect();
    cx.set_global(Pending {
        next_id: queue.len() as u64,
        queue,
        ..Pending::default()
    });
    let size = size(cx);
    cx.global_mut::<DraftState>().history.resize(size);
    if size == 0 {
        clear_file(cx, false);
        return;
    }
    show(cx, History::default());
    want(cx, Wanted::Read);
}

fn want(cx: &mut App, wanted: Wanted) {
    let pending = cx.global_mut::<Pending>();
    pending.wanted = pending.wanted.max(wanted);
    sync(cx);
}

/// テキストウィンドウで行った履歴の操作（覚えた・消した・ピン留め）を保存する。
/// 画面の一覧そのものは書かず、ほかのデバイスの履歴と混ぜた今の履歴に操作を当てて書く
pub fn save(cx: &mut App) {
    let ops = cx.global_mut::<DraftState>().history.take_ops();
    for op in ops {
        push(cx, op.into());
    }
    remember(cx);
    sync(cx);
}

fn push(cx: &mut App, change: Change) {
    let at = now_ms(cx);
    let late = !can_sync(cx);
    let pinned: HashSet<String> = match change {
        Change::Clear { .. } => cx
            .global::<DraftState>()
            .history
            .pinned_texts()
            .into_iter()
            .collect(),
        _ => HashSet::new(),
    };
    let pending = cx.global_mut::<Pending>();
    let id = pending.next_id;
    pending.next_id += 1;
    history_sync::push(
        &mut pending.queue,
        Queued {
            change,
            at,
            late,
            id,
        },
        |text| pinned.contains(text),
    );
}

/// まだ書いていない操作を、デバイスの手元に控える
fn remember(cx: &App) {
    if let Err(error) = history_sync::save(&queue_path(cx), &cx.global::<Pending>().queue) {
        log::warn!("couldn't keep the unsaved draft history on this device: {error}");
    }
}

/// 保存先と読み書きしてよいか。保存先が無い間・替えている間と、件数などの設定をまだ読めていない間は、操作を預かったままにする
fn can_sync(cx: &App) -> bool {
    let settings = cx.global::<Settings>();
    !settings.problems.folder_unavailable()
        && settings.loaded()
        && !settings.moving()
        && !storage::quitting(cx)
}

/// 預かった操作を裏で書き、混ぜた履歴をテキストウィンドウに入れる。1つずつ行い、その間に届いたものは終わってから続けて行う
pub fn sync(cx: &mut App) {
    if !can_sync(cx) {
        return;
    }
    let size = size(cx);
    let pending = cx.global_mut::<Pending>();
    if pending.running {
        return;
    }
    let wanted = std::mem::take(&mut pending.wanted);
    if pending.queue.is_empty() && (wanted == Wanted::Nothing || size == 0) {
        return;
    }
    pending.running = true;
    let queue = pending.queue.clone();
    let path = path(cx);
    let settings = cx.global::<Settings>();
    let directory = settings.directory.clone();
    let chosen = settings.device.settings_dir.is_some();
    let started = Instant::now();
    let work = {
        let (path, directory, queue) = (path.clone(), directory.clone(), queue.clone());
        storage::run(cx, move || {
            // 外れたドライブの場所に、普通のフォルダーを作らない
            if settings_files::unavailable_place(&directory, chosen).is_some() {
                return Err(Failure::Unavailable);
            }
            // まだ落としていない iCloud のファイルは読めないか読み飛ばすので、落とし始める。落ちたら、見張りが混ぜて読み直す
            crate::platform::download_settings(&directory);
            history_sync::sync(&path, size, &queue, wanted == Wanted::Merge).map_err(Failure::Other)
        })
    };
    cx.spawn(async move |cx| {
        let result = work.await;
        cx.update(|cx| {
            cx.global_mut::<Pending>().running = false;
            let failed = match result {
                Ok(history) => {
                    log::info!(
                        "synced draft history: {} entries, {} changes, {} ms",
                        history.entries.len(),
                        queue.len(),
                        started.elapsed().as_millis()
                    );
                    written(cx, &queue);
                    // 待つ間に保存先や件数が替わっていたら、替わった後のものを読み直す
                    if self::path(cx) == path && self::size(cx) == size {
                        show(cx, history);
                    } else {
                        let pending = cx.global_mut::<Pending>();
                        pending.wanted = pending.wanted.max(Wanted::Read);
                    }
                    false
                }
                Err(failure) => {
                    let pending = cx.global_mut::<Pending>();
                    pending.wanted = pending.wanted.max(wanted);
                    for queued in &mut pending.queue {
                        queued.late = true;
                    }
                    match failure {
                        // 見失ったことを画面に出し、戻るまで見回る。戻ったら、預かった操作を書く
                        Failure::Unavailable => crate::settings::reload(cx),
                        Failure::Other(error) => {
                            log::warn!("couldn't sync draft history: {error}")
                        }
                    }
                    true
                }
            };
            // 失敗したら、預かったまま、次の操作か、ほかで変わった知らせのときに書き直す
            if !failed {
                sync(cx);
            }
        });
    })
    .detach();
}

enum Failure {
    Unavailable,
    Other(String),
}

/// 書き終えた操作を、預かった分と控えから除く
pub(crate) fn written(cx: &mut App, queue: &[Queued]) {
    if queue.is_empty() {
        return;
    }
    let ids: HashSet<u64> = queue.iter().map(|queued| queued.id).collect();
    cx.global_mut::<Pending>()
        .queue
        .retain(|queued| !ids.contains(&queued.id));
    // 終えるときの処理（`unsaved`）が引き継いだ後は、そちらが控えを消す。ここで書き直すと、消した後に控えが戻ることがある
    if !storage::finished(cx) {
        remember(cx);
    }
}

/// 保存先の履歴に、まだ書いていない操作を当てて、テキストウィンドウに入れる。
/// たどっている途中なら、たどり終えるまで今の並びを保つ（DraftHistory::reload）
fn show(cx: &mut App, history: History) {
    let history =
        history_sync::apply_all(history, &cx.global::<Pending>().queue).truncated(size(cx));
    let state = &cx.global::<DraftState>().history;
    let pinned = history.pinned_texts();
    let texts = history.texts();
    let pins_differ = texts
        .iter()
        .any(|text| state.is_pinned(text) != pinned.contains(text));
    if state.entries() != texts || pins_differ {
        cx.global_mut::<DraftState>().history.reload(texts, pinned);
        crate::draft::refresh(cx);
    }
}

/// 履歴を消し、消した時刻を置く。`always` が false なら、消す履歴があるときだけ置く（件数が 0 のデバイスが起動のたびに
/// 時刻を置くと、ほかのデバイスがその後に覚えた履歴まで消すため。docs/config.md「履歴」）
fn clear_file(cx: &mut App, always: bool) {
    let pins = size(cx) == 0;
    push(cx, Change::Clear { always, pins });
    remember(cx);
    sync(cx);
}

/// 履歴の件数が変わった。テキストウィンドウの履歴を縮め、0 にしたら保存した履歴も消す。
/// `chosen` は、このデバイスで 0 にしたとき。ほかのデバイスの履歴も含めて見せなくする（docs/config.md「履歴」）
pub(crate) fn resize(cx: &mut App, chosen: bool) {
    let size = size(cx);
    cx.global_mut::<DraftState>().history.resize(size);
    if size == 0 {
        clear_file(cx, chosen);
    } else {
        want(cx, Wanted::Merge);
    }
    crate::draft::refresh(cx);
}

/// 「履歴を削除...」。テキストウィンドウの履歴と、保存した履歴を消す。ピン留めした履歴は残す
pub fn clear(cx: &mut App) {
    // 件数が 0 のデバイスで時刻を置くと、ほかのデバイスがその後に覚えた履歴まで消す（docs/config.md「履歴」）
    let always = size(cx) != 0;
    clear_file(cx, always);
    cx.global_mut::<DraftState>().history.clear();
    crate::draft::refresh(cx);
}

/// 保存先を替えた。替えた先の、混ぜて書いた履歴をテキストウィンドウに読み直す
pub(crate) fn reload_after_move(cx: &mut App) {
    want(cx, Wanted::Read);
}

/// ほかのデバイスの履歴のファイルが変わったか、見失った保存先が戻った。混ぜた履歴を自分のファイルにも入れ、
/// テキストウィンドウの履歴を読み直す
pub fn merge_from_other_devices(cx: &mut App) {
    want(cx, Wanted::Merge);
}

/// 保存先を替えるときに、替える前の保存先へ書く操作。もう書けているかもしれないものとして渡す
pub(crate) fn queued(cx: &App) -> Vec<Queued> {
    cx.global::<Pending>()
        .queue
        .iter()
        .cloned()
        .map(|queued| Queued {
            late: true,
            ..queued
        })
        .collect()
}

/// 終えるときに、まだ書いていない操作を書く処理。書けたら控えも消す
pub(crate) fn unsaved(cx: &App) -> Option<impl FnOnce() + Send + 'static + use<>> {
    let settings = cx.global::<Settings>();
    if settings.problems.folder_unavailable() || !settings.loaded() {
        return None;
    }
    // 途中の読み書きが先に書き終えていることがある
    let queue = queued(cx);
    if queue.is_empty() {
        return None;
    }
    let (path, queue_path, size) = (path(cx), queue_path(cx), size(cx));
    let directory = settings.directory.clone();
    let chosen = settings.device.settings_dir.is_some();
    Some(move || {
        if settings_files::unavailable_place(&directory, chosen).is_some() {
            return;
        }
        match history_sync::sync(&path, size, &queue, false) {
            Ok(_) => {
                if let Err(error) = history_sync::save(&queue_path, &[]) {
                    log::warn!("couldn't remove the saved draft history changes: {error}");
                }
            }
            Err(error) => log::warn!("couldn't save draft history before exiting: {error}"),
        }
    })
}
