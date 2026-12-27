//! 履歴の操作を、保存先のファイルに後から書く処理と、まだ書いていない操作のデバイスの手元の控え
//! （docs/config.md「保存先を待たない」）

use std::{fs, io, path::Path, time::SystemTime};

use serde::{Deserialize, Serialize};

use crate::{
    atomic_file,
    history_store::{self, History, HistoryOp, LoadError},
};

/// 控えのファイルの名前。device.json と同じフォルダーに置く
pub const FILE_NAME: &str = "history-pending.json";
const VERSION: u8 = 1;

/// 保存先のファイルに当てる操作
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Change {
    Record {
        text: String,
    },
    /// 消した本文は、控えにも本文のまま残さず、ハッシュ（`history_store::tomb_key`）で持つ
    Delete {
        key: String,
    },
    Pin {
        text: String,
    },
    Unpin {
        text: String,
    },
    /// 履歴をすべて消す
    Clear {
        /// false なら、消す履歴があるときだけ消した時刻を置く（docs/config.md「履歴」）
        always: bool,
        /// ピン留めも消す（件数を 0 にしたとき）
        pins: bool,
    },
}

impl From<HistoryOp> for Change {
    fn from(op: HistoryOp) -> Self {
        match op {
            HistoryOp::Record { text } => Self::Record { text },
            HistoryOp::Delete { text } => Self::Delete {
                key: history_store::tomb_key(&text),
            },
            HistoryOp::Pin { text } => Self::Pin { text },
            HistoryOp::Unpin { text } => Self::Unpin { text },
        }
    }
}

/// まだ保存先に書いていない操作の1つ
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    #[serde(flatten)]
    pub change: Change,
    /// 操作を受けた時刻。UNIX のミリ秒
    pub at: u64,
    /// 受けてすぐには書けなかったもの（保存先が無い・書くのに失敗した・前の起動から残った）。もう書けているかもしれず、
    /// 受けてからの間に、ほかのデバイスが履歴を足していることもある
    #[serde(skip, default = "late")]
    pub late: bool,
    /// 書き終えたものを見分ける番号
    #[serde(skip)]
    pub id: u64,
}

fn late() -> bool {
    true
}

impl Queued {
    fn apply(&self, history: &History) -> History {
        match &self.change {
            // 書けた後に控えを消す前に終わると、次の起動でもう一度当てる。同じ本文を2回にしない
            Change::Record { text }
                if self.late
                    && history
                        .entries
                        .iter()
                        .any(|entry| entry.text == *text && entry.at >= self.at) =>
            {
                history.clone()
            }
            Change::Record { text } => {
                history.apply(&HistoryOp::Record { text: text.clone() }, self.at)
            }
            // もう消してあるなら、消した後に覚え直した同じ本文まで消さない
            Change::Delete { key }
                if self.late
                    && history
                        .deleted
                        .iter()
                        .any(|entry| entry.text == *key && entry.at >= self.at) =>
            {
                history.clone()
            }
            Change::Delete { key } => history.without_key(key, self.at),
            // その後にほかのデバイスが付け外ししていても、書き終えた分で戻さない
            Change::Pin { text } | Change::Unpin { text }
                if self.late
                    && history
                        .pinned
                        .iter()
                        .chain(&history.unpinned)
                        .any(|entry| entry.text == *text && entry.at >= self.at) =>
            {
                history.clone()
            }
            Change::Pin { text } => history.apply(&HistoryOp::Pin { text: text.clone() }, self.at),
            Change::Unpin { text } => {
                history.apply(&HistoryOp::Unpin { text: text.clone() }, self.at)
            }
            Change::Clear { always, .. } if !always && history.entries.is_empty() => {
                history.clone()
            }
            Change::Clear { .. } if self.late && history.cleared_at >= self.at => history.clone(),
            Change::Clear { pins, .. } => {
                let mut history = history.clone();
                if *pins {
                    history.pinned.clear();
                }
                history.cleared(self.at)
            }
        }
    }

    /// 消した時刻を、このデバイスのファイルの履歴とだけ比べて決めるか。受けた後にほかのデバイスが足した履歴まで消さないため
    fn clears_own_only(&self) -> bool {
        self.late && matches!(self.change, Change::Clear { .. })
    }
}

/// 履歴に、まだ書いていない操作を順に当てる
pub fn apply_all(history: History, queue: &[Queued]) -> History {
    queue
        .iter()
        .fold(history, |history, queued| queued.apply(&history))
}

/// 控えに操作を足す。後の操作で要らなくなる本文は、控えからも除く。消した本文を手元に残さないため。
/// `is_pinned` は、画面の履歴でその本文がピン留めされているか（「履歴を削除...」で残すもの）
pub fn push(queue: &mut Vec<Queued>, queued: Queued, is_pinned: impl Fn(&str) -> bool) {
    match &queued.change {
        Change::Delete { key } => queue.retain(|earlier| match &earlier.change {
            Change::Record { text } | Change::Pin { text } | Change::Unpin { text } => {
                history_store::tomb_key(text) != *key
            }
            Change::Delete { .. } | Change::Clear { .. } => true,
        }),
        // 解除した操作は残す。保存先のファイルではまだピン留めされていて、除くと消えずに残るため
        Change::Clear { pins, .. } => queue.retain(|earlier| match &earlier.change {
            Change::Record { text } | Change::Pin { text } => !pins && is_pinned(text),
            Change::Unpin { .. } | Change::Delete { .. } | Change::Clear { .. } => true,
        }),
        // 同じ本文の付け外しは、最後の1つだけを残す。時計の進んだデバイスの履歴に続けて当てると、前の操作の印のほうが新しく見えて、
        // 後の操作を飛ばすため。「履歴を削除...」より前の分は、そこで残すかを決めるので除かない
        Change::Pin { text } | Change::Unpin { text } => {
            let since_clear = queue
                .iter()
                .rposition(|earlier| matches!(earlier.change, Change::Clear { .. }))
                .map_or(0, |last| last + 1);
            let mut index = 0;
            queue.retain(|earlier| {
                index += 1;
                index <= since_clear
                    || !matches!(&earlier.change,
                        Change::Pin { text: other } | Change::Unpin { text: other } if other == text)
            });
        }
        Change::Record { .. } => {}
    }
    queue.push(queued);
}

/// 操作を保存先のファイルに書き、ほかのデバイスの履歴と混ぜた履歴を返す。`path` はこのデバイスの履歴のファイル、
/// `size` は履歴の件数。`merge` なら、操作が無くても、混ぜた履歴を自分のファイルに入れる
pub fn sync(path: &Path, size: usize, queue: &[Queued], merge: bool) -> Result<History, String> {
    // 読めなかったファイルを空の履歴として書くと、その履歴が届いた分に置き換わる。壊れたファイルは写して退けてから書き、
    // 読めないだけ（一時的なエラー）なら書かない
    let own = match history_store::load(path) {
        Ok(own) => own,
        Err(LoadError::Invalid(problem)) => {
            log::warn!("couldn't read draft history: {problem}");
            if let Some(backup) = history_store::set_aside(path, SystemTime::now())
                .map_err(|error| error.to_string())?
            {
                log::info!(
                    "set aside the unreadable draft history to {}",
                    backup.display()
                );
            }
            History::default()
        }
        Err(error) => return Err(error.to_string()),
    };
    let own_only = queue
        .iter()
        .rposition(Queued::clears_own_only)
        .map_or(0, |last| last + 1);
    let cleared = apply_all(own.clone(), &queue[..own_only]);
    let clears = cleared != own;
    let merged = history_store::merge_others(cleared, path);
    let next = apply_all(merged.clone(), &queue[own_only..]).truncated(size);
    // 変わっていなければ書かない。保存先を同期していると、書くたびにほかのデバイスへ送られるため
    if clears || next != merged.truncated(size) || (merge && next != own) {
        log::info!("saving draft history: {} entries", next.entries.len());
        history_store::save(path, &next).map_err(|error| error.to_string())?;
    }
    Ok(next)
}

#[derive(Serialize, Deserialize)]
struct FileFormat {
    version: u8,
    changes: Vec<Queued>,
}

/// 前の起動で書けずに残った操作を読む。無ければ空
pub fn load(path: &Path) -> Result<Vec<Queued>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    // 中身の文は、本文がログに残らないよう出さない
    match serde_json::from_str::<FileFormat>(&text) {
        Ok(file) if file.version == VERSION => Ok(file.changes),
        Ok(_) => Err("unknown version".into()),
        Err(error) => Err(format!("invalid data ({:?})", error.classify())),
    }
}

/// `load` と同じ。読めなければ、次に控えるときに書き換えて失わないよう、同じフォルダーの別の名前に退けてから、空で始める
pub fn load_or_set_aside(path: &Path, now: SystemTime) -> Vec<Queued> {
    load(path).unwrap_or_else(|error| {
        log::warn!("couldn't read the unsaved draft history: {error}");
        match history_store::set_aside(path, now) {
            Ok(Some(copy)) => log::info!("set it aside to {}", copy.display()),
            Ok(None) => {}
            Err(error) => log::warn!("couldn't set it aside: {error}"),
        }
        Vec::new()
    })
}

/// まだ書いていない操作を控える。無ければファイルを消す。
/// ADR: 画面のスレッドで、コピーのたびに書く。保存先に書き終える前に、強制終了・シャットダウンでアプリが終わっても、
/// 次の起動で書けるようにするため。デバイスの手元のファイルなので、待ちは気づかない長さで済む
pub fn save(path: &Path, queue: &[Queued]) -> io::Result<()> {
    if queue.is_empty() {
        return atomic_file::remove(path);
    }
    let text = serde_json::to_string(&FileFormat {
        version: VERSION,
        changes: queue.to_vec(),
    })
    .expect("history changes are serializable");
    atomic_file::write_private_unsynced(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn queued(change: Change, at: u64) -> Queued {
        Queued {
            change,
            at,
            late: false,
            id: 0,
        }
    }
    fn record(text: &str, at: u64) -> Queued {
        queued(Change::Record { text: text.into() }, at)
    }
    fn pin(text: &str, at: u64) -> Queued {
        queued(Change::Pin { text: text.into() }, at)
    }
    fn unpin(text: &str, at: u64) -> Queued {
        queued(Change::Unpin { text: text.into() }, at)
    }
    fn delete(text: &str, at: u64) -> Queued {
        queued(HistoryOp::Delete { text: text.into() }.into(), at)
    }
    fn clear(at: u64) -> Queued {
        queued(
            Change::Clear {
                always: true,
                pins: false,
            },
            at,
        )
    }
    fn late(mut queued: Queued) -> Queued {
        queued.late = true;
        queued
    }
    fn file(path: &Path, queue: &[Queued]) {
        history_store::save(path, &apply_all(History::default(), queue)).unwrap();
    }
    fn saved(path: &Path) -> Vec<String> {
        history_store::load(path).unwrap().texts()
    }

    #[test]
    fn writes_the_changes_in_order_on_top_of_the_other_devices() {
        let dir = TempDir::new("history-sync-order");
        let own = dir.join("own.json");
        file(&own, &[record("a", 10)]);
        file(&dir.join("other.json"), &[record("b", 20)]);
        let next = sync(&own, 10, &[record("c", 30), record("d", 30)], false).unwrap();
        assert_eq!(next.texts(), ["a", "b", "c", "d"]);
        assert_eq!(saved(&own), ["a", "b", "c", "d"]);
    }

    #[test]
    fn reads_without_writing_unless_merging() {
        let dir = TempDir::new("history-sync-read");
        let own = dir.join("own.json");
        file(&own, &[record("a", 10)]);
        file(&dir.join("other.json"), &[record("b", 20)]);
        assert_eq!(sync(&own, 10, &[], false).unwrap().texts(), ["a", "b"]);
        assert_eq!(saved(&own), ["a"]);
        assert_eq!(sync(&own, 10, &[], true).unwrap().texts(), ["a", "b"]);
        assert_eq!(saved(&own), ["a", "b"]);
    }

    #[test]
    fn replaying_written_changes_does_not_change_the_history() {
        let dir = TempDir::new("history-sync-replay");
        let own = dir.join("own.json");
        file(&own, &[record("old", 1)]);
        let mut queue = Vec::new();
        for item in [
            record("a", 10),
            delete("old", 11),
            clear(12),
            record("b", 13),
            pin("b", 14),
            record("c", 15),
            record("b", 16),
            delete("c", 17),
            record("c", 18),
            pin("c", 19),
            unpin("c", 20),
        ] {
            push(&mut queue, item, |_| false);
        }
        let first = sync(&own, 10, &queue, false).unwrap();
        let again: Vec<Queued> = queue.into_iter().map(late).collect();
        assert_eq!(sync(&own, 10, &again, false).unwrap(), first);
        // 書いた後に、ほかのデバイスが外したピン留めも、付け直さない
        file(
            &dir.join("other.json"),
            &[record("b", 30), pin("b", 31), unpin("b", 32)],
        );
        assert!(!sync(&own, 10, &again, false)
            .unwrap()
            .pinned_texts()
            .contains(&"b".to_owned()));
    }

    #[test]
    fn replaying_a_part_after_the_rest_was_written_keeps_the_order() {
        let dir = TempDir::new("history-sync-replay-part");
        let own = dir.join("own.json");
        file(&own, &[record("a", 10), record("b", 20)]);
        let queue = [
            late(record("a", 10)),
            late(record("b", 20)),
            record("c", 30),
        ];
        assert_eq!(
            sync(&own, 10, &queue, false).unwrap().texts(),
            ["a", "b", "c"]
        );
    }

    #[test]
    fn a_late_clear_keeps_what_the_other_devices_recorded_since() {
        let dir = TempDir::new("history-sync-late-clear");
        let own = dir.join("own.json");
        file(&own, &[record("a", 10)]);
        file(
            &dir.join("other.json"),
            &[record("before", 20), record("after", 40)],
        );
        let queue = [late(clear(30)), record("b", 50)];
        assert_eq!(
            sync(&own, 10, &queue, false).unwrap().texts(),
            ["after", "b"]
        );
        assert_eq!(history_store::load(&own).unwrap().cleared_at, 30);
    }

    #[test]
    fn a_clear_also_hides_entries_from_a_device_whose_clock_is_ahead() {
        let dir = TempDir::new("history-sync-clear");
        let own = dir.join("own.json");
        file(&own, &[record("a", 10), pin("a", 11)]);
        file(&dir.join("other.json"), &[record("ahead", 900)]);
        assert_eq!(sync(&own, 10, &[clear(30)], false).unwrap().texts(), ["a"]);
    }

    #[test]
    fn a_history_size_of_zero_clears_the_pins_once() {
        let dir = TempDir::new("history-sync-zero");
        let own = dir.join("own.json");
        file(&own, &[record("a", 10), pin("a", 11)]);
        let clear = |at| {
            queued(
                Change::Clear {
                    always: false,
                    pins: true,
                },
                at,
            )
        };
        assert!(sync(&own, 0, &[clear(30)], false)
            .unwrap()
            .texts()
            .is_empty());
        assert_eq!(history_store::load(&own).unwrap().cleared_at, 30);
        // 消す履歴が無ければ、時刻を進めない
        sync(&own, 0, &[clear(50)], false).unwrap();
        assert_eq!(history_store::load(&own).unwrap().cleared_at, 30);
    }

    #[test]
    fn sets_aside_an_unreadable_file_and_does_not_write_when_it_cannot_be_read() {
        let dir = TempDir::new("history-sync-broken");
        let own = dir.join("own.json");
        fs::write(&own, "{").unwrap();
        assert_eq!(
            sync(&own, 10, &[record("a", 10)], false).unwrap().texts(),
            ["a"]
        );
        assert!(dir.has_file_starting_with("own.broken-"));
        // フォルダーは、読み出せないファイルと同じ種類のエラーになる
        let blocked = dir.join("blocked.json");
        fs::create_dir_all(&blocked).unwrap();
        assert!(sync(&blocked, 10, &[record("a", 10)], false).is_err());
        assert!(blocked.is_dir());
    }

    #[test]
    fn deleting_and_clearing_drop_the_texts_from_the_queue() {
        let mut queue = Vec::new();
        for item in [record("a", 1), record("secret", 2), pin("secret", 3)] {
            push(&mut queue, item, |_| false);
        }
        push(&mut queue, delete("secret", 4), |_| false);
        assert_eq!(queue, [record("a", 1), delete("secret", 4)]);
        push(&mut queue, record("kept", 5), |_| false);
        push(&mut queue, pin("kept", 6), |_| false);
        push(&mut queue, unpin("b", 7), |_| false);
        push(&mut queue, clear(8), |text| text == "kept");
        assert_eq!(
            queue,
            [
                delete("secret", 4),
                record("kept", 5),
                pin("kept", 6),
                unpin("b", 7),
                clear(8)
            ]
        );
    }

    #[test]
    fn only_the_last_pin_or_unpin_of_a_text_counts_even_if_another_clock_is_ahead() {
        let dir = TempDir::new("history-sync-toggle");
        let own = dir.join("own.json");
        file(&own, &[record("a", 1000)]);
        let mut queue = Vec::new();
        for item in [late(pin("a", 10)), late(pin("b", 11)), late(unpin("a", 20))] {
            push(&mut queue, item, |_| false);
        }
        assert_eq!(queue, [late(pin("b", 11)), late(unpin("a", 20))]);
        assert!(sync(&own, 10, &queue, false)
            .unwrap()
            .pinned_texts()
            .is_empty());
        // 「履歴を削除...」が残した本文は、後で外しても残る
        let mut queue = Vec::new();
        for item in [pin("a", 10), clear(15), unpin("a", 20)] {
            push(&mut queue, item, |text| text == "a");
        }
        assert_eq!(queue, [pin("a", 10), clear(15), unpin("a", 20)]);
        assert_eq!(sync(&own, 10, &queue, false).unwrap().texts(), ["a"]);
    }

    #[test]
    fn keeps_the_queue_in_a_private_file_without_the_deleted_text() {
        let dir = TempDir::new("history-sync-queue");
        let path = dir.join(FILE_NAME);
        assert_eq!(load(&path), Ok(Vec::new()));
        let queue = [record("a", 1), delete("secret", 2), clear(3)];
        save(&path, &queue).unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("secret"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // 読み直したものは、もう書けているかもしれないものとして当てる
        assert_eq!(load(&path).unwrap(), queue.map(late));
        save(&path, &[]).unwrap();
        assert!(!path.exists());
        fs::write(&path, "{").unwrap();
        assert!(load(&path).is_err());
        assert_eq!(load_or_set_aside(&path, SystemTime::now()), []);
        assert!(!path.exists());
        assert!(dir.has_file_starting_with("history-pending.broken-"));
    }
}
