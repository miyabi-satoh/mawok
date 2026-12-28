//! 設定の保存先のファイルを読み書きする処理を、画面のスレッドの外で1つずつ行う（docs/config.md「保存先を待たない」）
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use gpui_kit::{
    App, AsyncApp, FutureExt as _, Global, Task,
    base::async_util::{Sender, unbounded},
};

/// 保存先を替えるときに、替える前の保存先の読み書きが終わるのを待つ上限。
/// ADR: クラウドストレージの保存先でも、設定と履歴を読んで書くのは数秒で済む。応えない保存先を待ち続けると、
/// 応える保存先に替えて使い続けることもできない
pub const MOVE_LIMIT: Duration = Duration::from_secs(10);

/// 終えるときに、保存先に書き終えるのを待つ上限。
/// ADR: 手元のディスクなら待たずに終わり、クラウドストレージの保存先でも、設定のファイルを読んで書くのは数秒で済む。
/// 応えない保存先を待ち続けると、終了もシャットダウンも進まない。書けなかった履歴は控え（mawok_core::history_sync）に残る
pub const QUIT_LIMIT: Duration = Duration::from_secs(3);

/// 保存先に触れる順番と、終える途中の状態
#[derive(Default)]
pub struct Storage {
    line: Line,
    /// アプリを終える処理に入った。終える処理（`finish`）が残りをまとめて書くので、新しく書き始めない
    quitting: bool,
    /// 残りを書き始めた。続けて呼ばれても、もう一度は待たない
    finished: bool,
}
impl Global for Storage {}

/// 順番を待つ列。札は1枚だけあり、持っている処理だけが保存先に触れる。
/// ADR: 応えない保存先では、読み書きするスレッドが返ってこない。順番を待つ処理は札を待つだけでスレッドを使わないので、
/// 溜まっても、ほかの裏の処理（ファイルを開く など）を止めない
#[derive(Default, Clone)]
struct Line(Arc<Mutex<Waiting>>);

#[derive(Default)]
struct Waiting {
    taken: bool,
    /// 保存先が応えないので捨てた列。返ってきても、結果を使わない（`turn_to_move`）
    abandoned: bool,
    next: VecDeque<Sender<Turn>>,
}

impl Line {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 持っている間、ほかの処理を保存先に触れさせない。手放すと、待っている中でいちばん先に並んだ処理へ渡る
pub struct Turn(Option<Line>);
impl Turn {
    fn abandoned(&self) -> bool {
        self.0.as_ref().is_some_and(|line| line.lock().abandoned)
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        let Some(line) = self.0.take() else {
            return;
        };
        loop {
            let next = {
                let mut waiting = line.lock();
                let next = waiting.next.pop_front();
                waiting.taken = next.is_some();
                next
            };
            let Some(next) = next else {
                return;
            };
            match next.try_send(Turn(Some(line.clone()))) {
                Ok(()) => return,
                // 待つのをやめていた。戻ってきた札は、ここで次へ渡すので、手放したときの処理をさせない
                Err(error) => error.into_inner().0 = None,
            }
        }
    }
}

/// 順番を待つ。
/// ADR: 呼んだ時点で列に並ぶ。待ち始めた時点で並ぶと、裏の処理が動き出す順で前後し、古い設定が新しい設定の後に書かれる
pub fn turn(cx: &App) -> impl Future<Output = Turn> + Send + 'static + use<> {
    let line = cx.global::<Storage>().line.clone();
    let (give, take) = unbounded();
    let free = {
        let mut waiting = line.lock();
        let free = !std::mem::replace(&mut waiting.taken, true);
        if !free {
            waiting.next.push_back(give);
        }
        free
    };
    let mine = free.then(|| Turn(Some(line)));
    async move {
        match mine {
            Some(turn) => turn,
            // 渡す側は、渡すまで列に残る
            None => take.recv().await.unwrap_or(Turn(None)),
        }
    }
}

/// 保存先に触れる処理を、裏で行う。その間に列が捨てられたら、終わらないままにして、呼んだ側に古い結果を渡さない
pub fn run<R: Send + 'static>(cx: &App, work: impl FnOnce() -> R + Send + 'static) -> Task<R> {
    let turn = turn(cx);
    cx.background_executor().spawn(async move {
        let turn = turn.await;
        if !turn.abandoned() {
            let result = work();
            if !turn.abandoned() {
                return result;
            }
        }
        drop(turn);
        std::future::pending().await
    })
}

/// 保存先を替える順番を待つ。`MOVE_LIMIT` を過ぎても前の読み書きが終わらなければ、保存先が応えないとみなし、
/// その列を捨てて新しい列で始める。戻り値の2つめは、前の読み書きが終わったか
pub async fn turn_to_move(cx: &mut AsyncApp) -> (Turn, bool) {
    let waiting = cx
        .update(|cx| turn(cx))
        .with_timeout(MOVE_LIMIT, cx.background_executor());
    if let Ok(turn) = waiting.await {
        return (turn, true);
    }
    log::warn!("the settings folder doesn't respond; leaving it to change to another");
    let turn = cx.update(|cx| {
        let line = std::mem::take(&mut cx.global_mut::<Storage>().line);
        line.lock().abandoned = true;
        crate::settings::storage_abandoned(cx);
        crate::history_file::storage_abandoned(cx);
        turn(cx)
    });
    (turn.await, false)
}

/// もう取った順番で、保存先に触れる処理を裏で行う
pub fn run_in<R: Send + 'static>(
    turn: Turn,
    cx: &App,
    work: impl FnOnce() -> R + Send + 'static,
) -> Task<R> {
    cx.background_executor().spawn(async move {
        let _turn = turn;
        work()
    })
}

pub fn quitting(cx: &App) -> bool {
    cx.global::<Storage>().quitting
}

/// `finish` が、まだ書いていないものを引き継いだ
pub fn finished(cx: &App) -> bool {
    cx.global::<Storage>().finished
}

/// アプリを終える処理に入る。まだ書いていないものは `finish` がまとめて書く
pub fn start_quitting(cx: &mut App) {
    cx.global_mut::<Storage>().quitting = true;
}

/// 終えるときに、まだ書いていない設定と履歴を書く。2回目からは何もしない
pub fn finish(cx: &mut App) -> Task<()> {
    start_quitting(cx);
    if std::mem::replace(&mut cx.global_mut::<Storage>().finished, true) {
        return Task::ready(());
    }
    let settings = crate::settings::unsaved(cx);
    let history = crate::history_file::unsaved(cx);
    if settings.is_none() && history.is_none() {
        return Task::ready(());
    }
    run(cx, move || {
        if let Some(save) = settings {
            save();
        }
        if let Some(save) = history {
            save();
        }
    })
}

/// `finish` を `QUIT_LIMIT` まで待つ。戻り値は、書き終えたか
pub async fn finish_in_time(cx: &mut AsyncApp) -> bool {
    let finished = cx
        .update(finish)
        .with_timeout(QUIT_LIMIT, cx.background_executor())
        .await
        .is_ok();
    if !finished {
        warn_unfinished();
    }
    finished
}

/// ログアウト・サインアウトなど、OS が終えるとき。戻ると終わってしまうので、その場で `QUIT_LIMIT` まで待つ
pub fn finish_now(cx: &mut App) {
    let finishing = finish(cx);
    if cx
        .foreground_executor()
        .block_with_timeout(QUIT_LIMIT, finishing)
        .is_err()
    {
        warn_unfinished();
    }
}

fn warn_unfinished() {
    log::warn!("the settings folder doesn't respond; exiting without saving to it");
}
