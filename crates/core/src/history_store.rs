//! テキストウィンドウの履歴を、設定の置き場の `history/<デバイス>.json` に保存する処理と、ほかのデバイスの履歴との混ぜ方
//! （docs/config.md「履歴」）。各デバイスは自分のファイルだけを書き、読むときにすべてのファイルを混ぜる

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use crate::{atomic_file, settings_files};

/// 設定の置き場の中で、履歴のファイルを置くフォルダー
pub const DIR_NAME: &str = "history";
const VERSION: u8 = 1;

/// 設定の置き場 `settings_dir` での、デバイス `device_id` の履歴のファイル
pub fn path_in(settings_dir: &Path, device_id: &str) -> PathBuf {
    settings_dir
        .join(DIR_NAME)
        .join(format!("{device_id}.json"))
}

/// 混ぜた履歴の件数の上限。どのデバイスの件数の設定も、これより多くはできない
pub const MAX_MERGED_ENTRIES: usize = crate::config::MAX_DRAFT_HISTORY_SIZE as usize;

/// 前に保存してから画面で行った履歴の操作。一覧でなく操作を残し、書くときの履歴に順に当てる
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryOp {
    Record {
        text: String,
    },
    Delete {
        text: String,
    },
    /// 本文ごとに時刻を残し、ほかのデバイスにも状態を伝える
    Pin {
        text: String,
    },
    /// 古いピン留めが戻らないよう、解除した時刻を残す
    Unpin {
        text: String,
    },
}

/// 履歴の1件（docs/config.md「履歴」）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub text: String,
    /// 覚えた時刻。UNIX のミリ秒
    pub at: u64,
}

/// 履歴の全体。1つのデバイスのファイルの中身で、`entries` は古い順
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub entries: Vec<Entry>,
    /// 履歴を消した時刻。消していなければ 0
    pub cleared_at: u64,
    /// 1件ずつ消した本文の墓標（`text` は本文のハッシュ。`tomb_key`）と、消した時刻。その時刻までに覚えた同じ本文を、
    /// どのデバイスの分も見せない。消した時刻を残さないと、ほかのデバイスのファイルから同じ本文が戻るため。
    /// 本文そのものを残すと、パスワードなどをコピーして消しても、ファイルとクラウドストレージに平文で残るため、ハッシュにする
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted: Vec<Entry>,
    /// ピン留めした本文と時刻。ほかのデバイスの解除と新しい方を選ぶため残す
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned: Vec<Entry>,
    /// ピン留めを外した本文と時刻。古いピン留めがほかのデバイスから戻るのを防ぐ
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unpinned: Vec<Entry>,
}

/// 墓標に残す、本文のハッシュ。前の版が本文のまま残した墓標は、読むときにハッシュに直す（`tomb_key_of`）
pub fn tomb_key(text: &str) -> String {
    use sha2::Digest as _;
    let digest = sha2::Sha256::digest(text.as_bytes());
    format!("{TOMB_PREFIX}{}", crate::hex::to_hex(&digest))
}

const TOMB_PREFIX: &str = "sha256:";

/// 墓標の `text` を、ハッシュの形にする。前の版が残した本文の墓標もハッシュに直す
fn tomb_key_of(tomb: &str) -> String {
    let hashed = tomb
        .strip_prefix(TOMB_PREFIX)
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
    if hashed {
        tomb.to_string()
    } else {
        tomb_key(tomb)
    }
}

/// 古い順の `rows` を、`max` 件に収める。`pins`（`rows` にある、ピン留めの本文）は、新しい1件ずつを `max` を超えても残し、
/// 残りの枠に、ほかの行を新しいものから入れる
pub(crate) fn keep_pinned<T>(
    mut rows: Vec<T>,
    text_of: impl Fn(&T) -> &str,
    pins: &HashSet<String>,
    max: usize,
) -> Vec<T> {
    let mut slots = max.saturating_sub(pins.len());
    let mut seen_pins = HashSet::new();
    rows.reverse();
    rows.retain(|row| {
        let text = text_of(row);
        if pins.contains(text) {
            seen_pins.insert(text.to_owned())
        } else if slots > 0 {
            slots -= 1;
            true
        } else {
            false
        }
    });
    rows.reverse();
    rows
}

impl History {
    pub fn texts(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.text.clone())
            .collect()
    }

    /// 履歴にある本文のうち、最新の記録がピン留めのもの。同時刻は解除を優先する
    pub fn pinned_texts(&self) -> Vec<String> {
        let mut marks: HashMap<&str, (u64, bool)> = HashMap::new();
        for (entry, pinned) in self
            .pinned
            .iter()
            .map(|e| (e, true))
            .chain(self.unpinned.iter().map(|e| (e, false)))
        {
            let mark = marks.entry(&entry.text).or_insert((entry.at, pinned));
            if entry.at > mark.0 || (entry.at == mark.0 && !pinned) {
                *mark = (entry.at, pinned);
            }
        }
        let mut seen = HashSet::new();
        self.entries
            .iter()
            .filter(|entry| {
                marks.get(entry.text.as_str()).is_some_and(|mark| mark.1)
                    && seen.insert(entry.text.as_str())
            })
            .map(|entry| entry.text.clone())
            .collect()
    }

    /// ピン留めを残し、残りの枠に新しい履歴を入れる。ピン留めが上限を超えても消さない。
    pub fn truncated(mut self, max_entries: usize) -> Self {
        if max_entries == 0 {
            self.entries.clear();
            self.pinned.clear();
            self.unpinned.clear();
            return self;
        }
        let pins: HashSet<String> = self.pinned_texts().into_iter().collect();
        self.entries = keep_pinned(self.entries, |entry| &entry.text, &pins, max_entries);
        self
    }

    /// 操作を、受け取った時刻 `at` で当てる。覚えた本文の時刻は、消した時刻（履歴を消した時刻と1件ずつ消した時刻）と
    /// 最後の履歴より後にする。時計が戻っている・ほかのデバイスの時計が進んでいるときに、今覚えた本文が、
    /// 消したはずの履歴として落ちたり、古い方へ入ったりしないため
    pub fn apply(&self, op: &HistoryOp, at: u64) -> Self {
        match op {
            HistoryOp::Delete { text } => self.without(text, at),
            HistoryOp::Pin { text } | HistoryOp::Unpin { text } => {
                if !self.entries.iter().any(|entry| entry.text == *text) {
                    return self.clone();
                }
                let key = tomb_key(text);
                let latest = newest_at(
                    self.entries
                        .iter()
                        .chain(&self.pinned)
                        .chain(&self.unpinned)
                        .filter(|entry| entry.text == *text)
                        .chain(
                            self.deleted
                                .iter()
                                .filter(|entry| tomb_key_of(&entry.text) == key),
                        ),
                );
                let mark = Entry {
                    text: text.clone(),
                    at: at
                        .max(latest.saturating_add(1))
                        .max(self.cleared_at.saturating_add(1)),
                };
                let mut next = self.clone();
                // 本文ごとに新しい記録だけで決まるので、前の記録は残さない。切り替えるたびにファイルが伸びないため
                next.pinned.retain(|entry| entry.text != *text);
                next.unpinned.retain(|entry| entry.text != *text);
                if matches!(op, HistoryOp::Pin { .. }) {
                    next.pinned.push(mark);
                } else {
                    next.unpinned.push(mark);
                }
                next
            }
            HistoryOp::Record { text } => {
                let at = at
                    .max(self.cleared_at.saturating_add(1))
                    .max(
                        self.entries
                            .last()
                            .map_or(0, |entry| entry.at.saturating_add(1)),
                    )
                    .max(newest_at(&self.deleted).saturating_add(1));
                let mut next = self.clone();
                next.entries.push(Entry {
                    text: text.clone(),
                    at,
                });
                next
            }
        }
    }

    /// 1件を消した後の形。同じ本文はすべて消し、消した時刻を残す。消した時刻は、消す本文を覚えた時刻より前にしない
    /// （時計が戻っていると、消した本文がほかのデバイスから戻るため）
    pub fn without(&self, text: &str, now: u64) -> Self {
        self.without_key(&tomb_key(text), now)
    }

    /// `without` の、消す本文をハッシュ（`tomb_key`）で受けるもの
    pub fn without_key(&self, key: &str, now: u64) -> Self {
        let mut newest = 0;
        let mut others = |entries: &[Entry]| -> Vec<Entry> {
            let mut kept = Vec::with_capacity(entries.len());
            for entry in entries {
                if tomb_key(&entry.text) == key {
                    newest = newest.max(entry.at);
                } else {
                    kept.push(entry.clone());
                }
            }
            kept
        };
        let entries = others(&self.entries);
        let pinned = others(&self.pinned);
        let unpinned = others(&self.unpinned);
        let mut deleted = self.deleted.clone();
        deleted.push(Entry {
            text: key.to_owned(),
            at: now.max(newest),
        });
        Self {
            entries,
            cleared_at: self.cleared_at,
            deleted: merge_deleted(&deleted, &[], self.cleared_at),
            pinned,
            unpinned,
        }
    }

    /// 履歴を消した後の形。消した時刻は、今ある履歴のどれよりも前にならないようにする
    /// （時計が戻っていると、消した履歴がほかのデバイスから戻るため）。
    pub fn cleared(&self, now: u64) -> Self {
        // 1件ずつ消した記録とピン留めの記録も、消した時刻より前にする。消した記録は捨てるので、時計が戻っていて
        // それより後の時刻の記録を残すと、ほかのデバイスから同じ本文が戻るため
        let cleared_at = now.max(self.cleared_at).max(newest_at(
            self.entries
                .iter()
                .chain(&self.pinned)
                .chain(&self.unpinned)
                .chain(&self.deleted),
        ));
        let kept = self.pinned_texts();
        let kept_set: HashSet<&str> = kept.iter().map(String::as_str).collect();
        // 覚えた順を保つよう、消した時刻から1ミリ秒ずつずらす。同じ時刻にすると、本文の順に並び替わる
        let entries: Vec<Entry> = self
            .entries
            .iter()
            .filter(|entry| kept_set.contains(entry.text.as_str()))
            .zip(1..)
            .map(|(entry, after)| Entry {
                text: entry.text.clone(),
                at: cleared_at.saturating_add(after),
            })
            .collect();
        let mut pinned = entries.clone();
        pinned.sort_by(|a, b| a.text.cmp(&b.text));
        Self {
            entries,
            cleared_at,
            deleted: Vec::new(),
            pinned,
            unpinned: Vec::new(),
        }
    }
}

/// 2つのデバイスの履歴を混ぜる（docs/config.md「履歴」）。件数は `MAX_MERGED_ENTRIES` までで、
/// デバイスの件数には切り詰めない。結果は、どちらを先に渡したかに依らない。依ると、同じ時刻の履歴の順や
/// 切り詰めで落とす履歴がデバイスごとに違う
pub fn merge(local: &History, remote: &History) -> History {
    let cleared_at = local.cleared_at.max(remote.cleared_at);
    let deleted = merge_deleted(&local.deleted, &remote.deleted, cleared_at);
    let deleted_at: HashMap<&str, u64> = deleted
        .iter()
        .map(|entry| (entry.text.as_str(), entry.at))
        .collect();
    let kept = |entry: &Entry| {
        deleted_at
            .get(tomb_key(&entry.text).as_str())
            .is_none_or(|at| entry.at > *at)
    };
    let marks = |a: &[Entry], b: &[Entry]| {
        let mut result = newest_per_text(a.iter().chain(b), cleared_at);
        result.retain(kept);
        result.sort_by(|a, b| a.text.cmp(&b.text));
        result
    };
    let pinned = marks(&local.pinned, &remote.pinned);
    let unpinned = marks(&local.unpinned, &remote.unpinned);
    let unpin_times: HashMap<&str, u64> = unpinned
        .iter()
        .map(|entry| (entry.text.as_str(), entry.at))
        .collect();
    let active_pins: HashSet<&str> = pinned
        .iter()
        .filter(|entry| {
            unpin_times
                .get(entry.text.as_str())
                .is_none_or(|at| entry.at > *at)
        })
        .map(|entry| entry.text.as_str())
        .collect();
    let mut entries: Vec<Entry> = newest_per_text(local.entries.iter().chain(&remote.entries), 0)
        .into_iter()
        .filter(|entry| {
            (entry.at > cleared_at || active_pins.contains(entry.text.as_str())) && kept(entry)
        })
        .collect();
    entries.sort_by(|a, b| (a.at, &a.text).cmp(&(b.at, &b.text)));
    History {
        entries,
        cleared_at,
        deleted,
        pinned,
        unpinned,
    }
    .truncated(MAX_MERGED_ENTRIES)
}

/// 保存先を替えるときに、替える前の履歴（`history`）を、替えた先にある自分のファイル（`there`）に混ぜる。
/// `history` で履歴を消した時刻は、自分のファイルの履歴とピン留めにだけ当てて、替えた先には持っていかない。当てないと、
/// 前に使っていた保存先へ戻したときに、消した履歴が出てくる。持っていくと、
/// 替えた先を使うほかのデバイスが、それより前に覚えた履歴まで消える。`there` で1件ずつ消した・ピン留めを外した記録は、
/// 消した時刻より前のものも残す。落とすと、ほかのデバイスのファイルに残る同じ本文とピン留めが戻る
pub fn merge_moved(history: &History, there: &History) -> History {
    let newer = |entries: &[Entry]| -> Vec<Entry> {
        entries
            .iter()
            .filter(|entry| entry.at > history.cleared_at)
            .cloned()
            .collect()
    };
    let mine = History {
        cleared_at: 0,
        ..history.clone()
    };
    let pinned = newer(&there.pinned);
    let mut entries = there.entries.clone();
    // 消した後にピン留めした履歴は、覚えた時刻が消した時刻より前でも残す（`merge` と同じ）
    entries.retain(|entry| {
        entry.at > history.cleared_at || pinned.iter().any(|pin| pin.text == entry.text)
    });
    let there = History {
        entries,
        pinned,
        ..there.clone()
    };
    merge(&mine, &there)
}

/// 1件ずつ消した記録を合わせる。同じ本文は消した時刻の新しい方を残し、履歴を消した時刻までのものは落とす
/// （それより前に覚えた本文は、履歴を消した時刻で見せなくなっている）。並びは本文の順で、渡す順に依らない。
/// 前の版が本文のまま残した墓標は、ハッシュに直す
fn merge_deleted(local: &[Entry], remote: &[Entry], cleared_at: u64) -> Vec<Entry> {
    let keyed: Vec<Entry> = local
        .iter()
        .chain(remote)
        .map(|entry| Entry {
            text: tomb_key_of(&entry.text),
            at: entry.at,
        })
        .collect();
    let mut deleted = newest_per_text(keyed.iter(), cleared_at);
    deleted.sort_by(|a, b| a.text.cmp(&b.text));
    deleted
}

/// いちばん新しい時刻。無ければ 0
fn newest_at<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> u64 {
    entries.into_iter().map(|entry| entry.at).max().unwrap_or(0)
}

/// 同じ本文は時刻の新しい方を残し、`cleared_at` までのものは落とす。並びは決まらないので、呼ぶ側で並べる
fn newest_per_text<'a>(entries: impl Iterator<Item = &'a Entry>, cleared_at: u64) -> Vec<Entry> {
    let mut newest: HashMap<&str, u64> = HashMap::new();
    for entry in entries {
        let at = newest.entry(&entry.text).or_insert(entry.at);
        *at = (*at).max(entry.at);
    }
    newest
        .into_iter()
        .filter(|(_, at)| *at > cleared_at)
        .map(|(text, at)| Entry {
            text: text.to_string(),
            at,
        })
        .collect()
}

#[derive(Deserialize)]
struct Versioned {
    version: u8,
}

#[derive(Serialize, Deserialize)]
struct FileFormat {
    version: u8,
    #[serde(flatten)]
    history: History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadProblem {
    InvalidJson,
    UnknownVersion,
    InvalidShape,
}

impl std::fmt::Display for ReadProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidJson => "invalid JSON",
            Self::UnknownVersion => "unknown version",
            Self::InvalidShape => "invalid data shape",
        })
    }
}

/// 保存先 `dir` の履歴のファイルのうち、まだ落としていないもの（`settings_files::is_not_downloaded`）
pub fn not_downloaded_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir.join(DIR_NAME))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| settings_files::icloud_original(&entry.path()))
        .filter(|path| settings_files::is_not_downloaded(path))
        .collect()
}

fn read_json<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, ReadProblem> {
    serde_json::from_str(text).map_err(|error| {
        if error.is_data() {
            ReadProblem::InvalidShape
        } else {
            ReadProblem::InvalidJson
        }
    })
}

/// JSON の本文を読む
pub fn parse(text: &str) -> Result<History, ReadProblem> {
    match read_json::<Versioned>(text)?.version {
        VERSION => Ok(read_json::<FileFormat>(text)?.history),
        _ => Err(ReadProblem::UnknownVersion),
    }
}

/// 履歴を保存用の JSON にする。
pub fn format(history: &History) -> String {
    serde_json::to_string(&FileFormat {
        version: VERSION,
        history: history.clone(),
    })
    .expect("history entries are serializable")
}

/// ファイルがなければ空を返す。ほかの読み込み失敗は理由の種類だけを返す
pub fn load(path: &Path) -> Result<History, LoadError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        // まだ落としていない iCloud のファイルを空の履歴とみて書くと、ほかのデバイスの写しを上書きする
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                && settings_files::is_not_downloaded(path) =>
        {
            return Err(LoadError::Io(io::ErrorKind::NotFound))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(History::default()),
        // 文字コードが壊れたファイルも、書き方の壊れたファイルと同じく、写して退けられるようにする
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            return Err(LoadError::Invalid(ReadProblem::InvalidJson))
        }
        Err(error) => return Err(LoadError::Io(error.kind())),
    };
    parse(&text).map_err(LoadError::Invalid)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    Invalid(ReadProblem),
    Io(io::ErrorKind),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(problem) => problem.fmt(formatter),
            Self::Io(kind) => write!(formatter, "I/O error ({kind:?})"),
        }
    }
}

/// このデバイスの履歴（`history`。ファイルは `own`）に、同じフォルダーのほかのデバイスのファイルを混ぜる。
/// 読めないファイルは、ログに出して飛ばす。書きかけを読んだだけのことがあり、ほかのデバイスのファイルには手を付けないため
pub fn merge_others(history: History, own: &Path) -> History {
    let mut merged = history;
    let Some(dir) = own.parent() else {
        return merged;
    };
    let others = match fs::read_dir(dir) {
        Ok(others) => others,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return merged,
        Err(error) => {
            log::warn!("couldn't list the draft history of the other devices: {error}");
            return merged;
        }
    };
    for other in others.flatten() {
        let path = other.path();
        if path == own || !is_device_file(&path) {
            continue;
        }
        match load_other(&path) {
            Ok(history) => merged = merge(&merged, &history),
            Err(error) => log::info!(
                "skipped the draft history {}: {error}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
        }
    }
    merged
}

/// デバイスの履歴のファイルか。読めなかった履歴の写し（`<名前>.broken-….json`。set_aside）は、混ぜずに残す
pub fn is_device_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "json")
        && path
            .file_stem()
            .is_some_and(|stem| !stem.to_string_lossy().contains(".broken-"))
}

/// ほかのデバイスのファイルを読む
fn load_other(path: &Path) -> Result<History, LoadError> {
    let text = fs::read_to_string(path).map_err(|error| LoadError::Io(error.kind()))?;
    parse(&text).map_err(LoadError::Invalid)
}

/// 一時ファイルへ書いてから差し替える。unix では履歴本文を所有者だけが
/// 読めるようにする。履歴も消した時刻も無ければ、空のファイルを作らず、無い状態にする。
pub fn save(path: &Path, history: &History) -> io::Result<()> {
    if *history == History::default() {
        return atomic_file::remove(path);
    }
    atomic_file::write_private(path, format(history).as_bytes())
}

/// 読めなかった履歴を同じフォルダーの `<名前>.broken-YYYYMMDD-HHMMSS.json` へ写してから消す。
/// 空で始めると次のコピーで上書きするので、先に写す。元を残すと、コピーせずに起動し直すたびに
/// 同じ中身の写しが増える。写した先を返す。元がなければ何もせず None
pub fn set_aside(path: &Path, now: SystemTime) -> io::Result<Option<PathBuf>> {
    let Some(backup) = atomic_file::back_up(path, now)? else {
        return Ok(None);
    };
    atomic_file::remove(path)?;
    Ok(Some(backup))
}

/// ピン留めは件数の内側に数えるので、0 でない件数はピン留めの数より小さくできない（0 は履歴を覚えない設定で、ピン留めも消す）
pub fn validate_history_size(size: u16, pinned_count: usize) -> Result<(), String> {
    if size != 0 && usize::from(size) < pinned_count {
        return Err(format!(
            "{}{pinned_count}",
            crate::error_codes::HISTORY_SIZE_BELOW_PINNED
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    use std::{
        fs,
        time::{Duration, UNIX_EPOCH},
    };

    fn history(entries: &[(&str, u64)], cleared_at: u64) -> History {
        History {
            entries: entries
                .iter()
                .map(|(text, at)| Entry {
                    text: text.to_string(),
                    at: *at,
                })
                .collect(),
            cleared_at,
            ..History::default()
        }
    }

    fn texts(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| text.to_string()).collect()
    }

    #[test]
    fn does_not_take_a_file_not_downloaded_from_icloud_as_empty() {
        let dir = TempDir::new("history-icloud");
        let path = dir.path().join("device.json");
        fs::write(dir.path().join(".device.json.icloud"), "").unwrap();
        assert!(matches!(load(&path), Err(LoadError::Io(_))));
    }

    #[test]
    fn lists_only_the_history_files_not_downloaded_from_icloud() {
        let dir = TempDir::new("history-icloud-list");
        assert!(not_downloaded_in(dir.path()).is_empty());
        let history = dir.join(DIR_NAME);
        fs::create_dir_all(&history).unwrap();
        // b は落とし終えていて、c は置き換えでない
        for name in [".a.json.icloud", ".b.json.icloud", "b.json", "c.json"] {
            fs::write(history.join(name), "").unwrap();
        }
        assert_eq!(not_downloaded_in(dir.path()), [history.join("a.json")]);
    }

    #[test]
    fn pins_survive_truncation_and_clear_but_not_deletion() {
        let pin = HistoryOp::Pin { text: "P".into() };
        let record = HistoryOp::Record { text: "C".into() };
        let original = history(&[("P", 1), ("A", 2), ("B", 3)], 0).apply(&pin, 4);
        let next = original.apply(&record, 5).truncated(3);
        assert_eq!(next.texts(), texts(&["P", "B", "C"]));
        assert_eq!(next.entries[0].at, 1);
        assert_eq!(next.clone().truncated(1).texts(), texts(&["P"]));
        let copied_pin = next
            .apply(&HistoryOp::Record { text: "P".into() }, 6)
            .truncated(3);
        assert_eq!(copied_pin.texts(), texts(&["B", "C", "P"]));
        let cleared = next.cleared(6);
        assert_eq!(merge(&cleared, &original).texts(), texts(&["P"]));
        let deleted = original.without("P", 0);
        let merged = merge(&deleted, &original);
        assert!(!merged.texts().contains(&"P".to_string()));
        let copied = merged.apply(&HistoryOp::Record { text: "P".into() }, 1);
        assert!(copied.pinned_texts().is_empty());
    }

    #[test]
    fn clearing_keeps_the_pinned_entries_in_order() {
        let mut original = history(&[("z", 1), ("a", 2), ("m", 3)], 0);
        for (text, at) in [("z", 4), ("a", 5), ("m", 6)] {
            original = original.apply(&HistoryOp::Pin { text: text.into() }, at);
        }
        let cleared = original.cleared(10);
        assert_eq!(cleared.texts(), texts(&["z", "a", "m"]));
        // 書いて読み直しても、消す前の履歴と混ぜても変わらない
        assert_eq!(parse(&format(&cleared)), Ok(cleared.clone()));
        assert_eq!(merge(&cleared, &original).texts(), texts(&["z", "a", "m"]));
        assert_eq!(merge(&cleared, &original).pinned_texts().len(), 3);
    }

    /// 替える前の保存先で履歴を消していても、替えた先にある履歴は、どのデバイスの分も消さない
    #[test]
    fn moving_does_not_take_the_time_of_clearing_along() {
        let history_before = history(&[("before", 60)], 50);
        let own_there = history(&[("own", 5)], 3);
        let other_there = history(&[("other", 20)], 0);
        let moved = merge_moved(&history_before, &own_there);
        assert_eq!(moved.cleared_at, 3);
        // 自分のファイルにあった履歴は、消した時刻までのものを落とす
        assert_eq!(moved.texts(), texts(&["before"]));
        assert!(merge(&moved, &other_there)
            .texts()
            .contains(&"other".to_string()));
    }

    /// 替えた先で1件ずつ消した・ピン留めを外した記録は、替える前の保存先で後から履歴を消していても残す
    #[test]
    fn moving_keeps_what_was_deleted_one_by_one_there() {
        let other_there = history(&[("secret", 30), ("pin", 31)], 0)
            .apply(&HistoryOp::Pin { text: "pin".into() }, 32);
        let own_there = merge(&history(&[("own", 5)], 3), &other_there)
            .without("secret", 40)
            .apply(&HistoryOp::Unpin { text: "pin".into() }, 41);
        let moved = merge_moved(&history(&[("before", 60)], 50), &own_there);
        assert_eq!(moved.texts(), texts(&["before"]));
        let merged = merge(&moved, &other_there);
        assert!(!merged.texts().contains(&"secret".to_string()));
        assert!(merged.pinned_texts().is_empty());
        // 消した時刻より後にピン留めしたものは残す
        let own_there = history(&[("kept", 10), ("gone", 11)], 0).apply(
            &HistoryOp::Pin {
                text: "kept".into(),
            },
            60,
        );
        let moved = merge_moved(&history(&[], 50), &own_there);
        assert_eq!(moved.texts(), texts(&["kept"]));
    }

    #[test]
    fn newest_pin_state_wins_and_unpin_wins_ties() {
        let original = history(&[("P", 1)], 0).apply(&HistoryOp::Pin { text: "P".into() }, 2);
        let unpinned = original.apply(&HistoryOp::Unpin { text: "P".into() }, 3);
        assert_eq!(merge(&original, &unpinned), merge(&unpinned, &original));
        assert!(merge(&original, &unpinned).pinned_texts().is_empty());
        let mut tie = original.clone();
        tie.unpinned = tie.pinned.clone();
        assert!(merge(&original, &tie).pinned_texts().is_empty());
        assert!(merge(&unpinned.cleared(4), &original).texts().is_empty());
    }

    #[test]
    fn pins_over_limit_and_legacy_files() {
        let legacy = parse(
            r#"{"version":1,"entries":[{"text":"P","at":1},{"text":"Q","at":2}],"cleared_at":0}"#,
        )
        .unwrap();
        assert!(legacy.pinned_texts().is_empty());
        let pinned = legacy
            .apply(&HistoryOp::Pin { text: "P".into() }, 3)
            .apply(&HistoryOp::Pin { text: "Q".into() }, 4);
        assert_eq!(pinned.clone().truncated(1).texts(), texts(&["P", "Q"]));
        assert!(pinned.truncated(0).pinned_texts().is_empty());
    }

    #[test]
    fn clearing_after_a_future_deletion_keeps_the_text_from_coming_back() {
        // 時計が戻っていて、消した時刻が今より後
        let deleted = history(&[("a", 1)], 0).without("a", 100);
        let cleared = deleted.cleared(50);
        assert!(cleared.cleared_at >= 100);
        assert!(merge(&cleared, &history(&[("a", 90)], 0))
            .texts()
            .is_empty());
    }

    #[test]
    fn deletion_beats_future_pin_after_clock_moves_back() {
        let old = history(&[("P", 2)], 0).apply(&HistoryOp::Pin { text: "P".into() }, 100);
        let deleted = old.without("P", 1);
        assert_eq!(deleted.deleted[0].at, 100);
        let merged = merge(&old, &deleted);
        assert!(merged.entries.is_empty());
        assert!(merged.pinned.is_empty());
    }

    #[test]
    fn round_trips() {
        let saved = history(&[("old", 1), ("new", 2)], 0);
        assert_eq!(parse(&format(&saved)), Ok(saved));
    }

    #[test]
    fn writes_the_times_next_to_the_texts() {
        assert_eq!(
            format(&history(&[("draft", 5)], 3)),
            r#"{"version":1,"entries":[{"text":"draft","at":5}],"cleared_at":3}"#
        );
    }

    #[test]
    fn mixes_the_files_of_the_other_devices_without_writing_them() {
        let dir = TempDir::new("history-merged");
        let own = dir.join("own.json");
        save(&own, &history(&[("a", 10), ("b", 30)], 0)).unwrap();
        let other = dir.join("other.json");
        let other_text = r#"{"version": 1, "entries": [{"text": "c", "at": 20}, {"text": "b", "at": 40}], "cleared_at": 5}"#;
        fs::write(&other, other_text).unwrap();
        // 書きかけなどで読めないファイルは飛ばす
        fs::write(dir.join("broken.json"), "{").unwrap();
        fs::write(dir.join("notes.txt"), "not a history").unwrap();
        let merged = merge_others(load(&own).unwrap(), &own);
        assert_eq!(merged, history(&[("a", 10), ("c", 20), ("b", 40)], 5));
        assert_eq!(fs::read_to_string(&other).unwrap(), other_text);
        // ほかのデバイスで消した時刻より前の履歴は、どのデバイスの分も落とす
        fs::write(&other, r#"{"version": 1, "entries": [], "cleared_at": 25}"#).unwrap();
        assert_eq!(
            merge_others(load(&own).unwrap(), &own),
            history(&[("b", 30)], 25)
        );
    }

    #[test]
    fn rejects_broken_json_and_unknown_versions() {
        assert_eq!(parse("{"), Err(ReadProblem::InvalidJson));
        assert_eq!(
            parse(r#"{"version": 2, "entries": [], "cleared_at": 0}"#),
            Err(ReadProblem::UnknownVersion)
        );
    }

    #[test]
    fn treats_a_file_with_broken_encoding_as_invalid() {
        let dir = TempDir::new("history-broken-encoding");
        let path = dir.join("a1b2c3d4.json");
        fs::write(&path, [0xff, 0xfe, b'{']).unwrap();
        assert_eq!(
            load(&path),
            Err(LoadError::Invalid(ReadProblem::InvalidJson))
        );
    }

    #[test]
    fn rejects_wrong_shape() {
        assert_eq!(
            parse(r#"{"version": 1, "entries": [1], "cleared_at": 0}"#),
            Err(ReadProblem::InvalidShape)
        );
        assert_eq!(
            parse(r#"{"version": 1, "entries": ["draft"], "cleared_at": 0}"#),
            Err(ReadProblem::InvalidShape)
        );
    }

    #[test]
    fn truncating_keeps_the_newest_entries_and_zero_keeps_none() {
        let saved = history(&[("1", 1), ("2", 2), ("3", 3)], 7);
        assert_eq!(
            saved.clone().truncated(2),
            history(&[("2", 2), ("3", 3)], 7)
        );
        assert_eq!(saved.truncated(0), history(&[], 7));
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = TempDir::new("history-missing");
        let path = dir.join("a1b2c3d4.json");
        assert_eq!(load(&path), Ok(History::default()));
    }

    #[test]
    fn saves_atomically_and_with_private_permissions() {
        let dir = TempDir::new("history-save");
        let path = dir.join("a1b2c3d4.json");
        let saved = history(&[("draft", 1)], 0);
        save(&path, &saved).unwrap();
        assert_eq!(load(&path), Ok(saved));
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn an_empty_history_leaves_no_file_unless_it_was_cleared() {
        let dir = TempDir::new("history-empty");
        let path = dir.join("a1b2c3d4.json");
        save(&path, &history(&[("draft", 1)], 0)).unwrap();
        save(&path, &History::default()).unwrap();
        assert!(!path.exists());
        // 消した時刻は、履歴が無くても置いておく
        save(&path, &history(&[], 9)).unwrap();
        assert_eq!(load(&path), Ok(history(&[], 9)));
    }

    #[test]
    fn operations_preserve_times_and_order() {
        let record = |text: &str| HistoryOp::Record { text: text.into() };
        let file = history(&[("X", 1), ("A", 2), ("B", 3)], 0);
        let next = file.truncated(3).apply(&record("C"), 10).truncated(3);
        assert_eq!(next, history(&[("A", 2), ("B", 3), ("C", 10)], 0));
        let next = next.apply(&record("D"), 5).apply(&record("E"), 5);
        assert_eq!(next.entries[3].at, 11);
        assert_eq!(next.entries[4].at, 12);
        assert_eq!(
            history(&[], 900).apply(&record("a"), 500).entries[0].at,
            901
        );
    }

    #[test]
    fn clearing_records_when_and_never_before_the_entries_it_clears() {
        assert_eq!(history(&[("a", 10)], 5).cleared(500), history(&[], 500));
        assert_eq!(history(&[("a", 900)], 5).cleared(500), history(&[], 900));
        assert_eq!(history(&[], 900).cleared(500), history(&[], 900));
    }

    #[test]
    fn reads_the_plain_tombstones_of_the_earlier_version_as_hashes() {
        // 前の版は、消した本文をそのまま墓標に残していた
        let earlier = History {
            deleted: vec![Entry {
                text: "a".into(),
                at: 10,
            }],
            ..History::default()
        };
        let merged = merge(&earlier, &history(&[("a", 5), ("b", 6)], 0));
        assert_eq!(merged.texts(), texts(&["b"]));
        assert_eq!(
            merged.deleted,
            [Entry {
                text: tomb_key("a"),
                at: 10
            }]
        );
    }

    #[test]
    fn deleting_drops_every_entry_of_the_text_and_records_when() {
        let deleted = history(&[("a", 1), ("b", 2), ("a", 3)], 0).without("a", 10);
        assert_eq!(deleted.texts(), texts(&["b"]));
        assert_eq!(
            deleted.deleted,
            [Entry {
                text: tomb_key("a"),
                at: 10
            }]
        );
        // 墓標に本文を残さない
        assert!(!serde_json::to_string(&deleted).unwrap().contains("\"a\""));
        // 時計が戻っていても、消した本文を覚えた時刻より前にはしない
        assert_eq!(history(&[("a", 50)], 0).without("a", 10).deleted[0].at, 50);
    }

    #[test]
    fn merging_does_not_bring_back_a_deleted_entry_from_another_device() {
        let local = history(&[("b", 2)], 0).without("a", 10);
        let remote = history(&[("a", 1), ("b", 2), ("c", 3)], 0);
        let merged = merge(&local, &remote);
        assert_eq!(merged.texts(), texts(&["b", "c"]));
        // 消した記録も混ぜた結果に残り、さらにほかのデバイスへ渡る
        assert_eq!(merged.deleted, local.deleted);
        assert_eq!(merge(&remote, &local), merged);
    }

    #[test]
    fn a_text_recorded_again_after_deleting_comes_back() {
        let deleted = history(&[("a", 1)], 0).without("a", 10);
        // 時計が戻っていても、消した時刻より後に覚えたことにする
        let again = deleted.apply(&HistoryOp::Record { text: "a".into() }, 5);
        assert_eq!(again.entries[0].at, 11);
        assert_eq!(
            merge(&again, &history(&[("a", 1)], 0)).texts(),
            texts(&["a"])
        );
    }

    #[test]
    fn clearing_or_a_later_clear_forgets_the_deleted_records() {
        let deleted = history(&[("a", 1), ("b", 2)], 0).without("a", 10);
        assert!(deleted.cleared(20).deleted.is_empty());
        assert!(merge(&deleted, &history(&[], 30)).deleted.is_empty());
    }

    #[test]
    fn merging_interleaves_both_sides_by_time() {
        assert_eq!(
            merge(
                &history(&[("a", 10), ("c", 30)], 0),
                &history(&[("b", 20), ("d", 40)], 0)
            ),
            history(&[("a", 10), ("b", 20), ("c", 30), ("d", 40)], 0)
        );
    }

    #[test]
    fn merging_takes_the_later_clear_and_drops_entries_up_to_it() {
        // ほかのデバイスで消した。消した時刻ちょうどの履歴も落とす
        assert_eq!(
            merge(
                &history(&[("a", 10), ("b", 20), ("c", 30)], 5),
                &history(&[("d", 15), ("e", 25)], 20)
            ),
            history(&[("e", 25), ("c", 30)], 20)
        );
        // 手元の側で消した
        assert_eq!(
            merge(
                &history(&[("c", 30)], 20),
                &history(&[("a", 10), ("b", 21)], 0)
            ),
            history(&[("b", 21), ("c", 30)], 20)
        );
    }

    #[test]
    fn merging_keeps_one_of_the_same_text_with_the_later_time() {
        assert_eq!(
            merge(
                &history(&[("a", 10), ("b", 20)], 0),
                &history(&[("b", 5), ("a", 30)], 0)
            ),
            history(&[("b", 20), ("a", 30)], 0)
        );
        // 手元に同じ本文が2回あっても、新しい方の1つにする
        assert_eq!(
            merge(
                &history(&[("a", 10), ("b", 20), ("a", 30)], 0),
                &History::default()
            ),
            history(&[("b", 20), ("a", 30)], 0)
        );
        assert_eq!(
            merge(&history(&[("a", 10)], 0), &history(&[("a", 10)], 0)),
            history(&[("a", 10)], 0)
        );
    }

    #[test]
    fn merging_keeps_the_newest_up_to_the_limit() {
        // 2つを合わせると上限を超える件数にする
        let count = MAX_MERGED_ENTRIES * 4 / 5;
        let side = |offset: u64| History {
            entries: (0..count as u64)
                .map(|index| Entry {
                    text: format!("{offset}-{index}"),
                    at: index * 2 + offset,
                })
                .collect(),
            ..History::default()
        };
        let merged = merge(&side(1), &side(2));
        assert_eq!(merged.entries.len(), MAX_MERGED_ENTRIES);
        // 時刻は 1 から 2 * count まで並ぶので、古い方から上限を超えた分を落とす
        let total = (count * 2) as u64;
        assert_eq!(merged.entries[0].at, total - MAX_MERGED_ENTRIES as u64 + 1);
        assert_eq!(merged.entries.last().unwrap().at, total);
        assert!(merged
            .entries
            .windows(2)
            .all(|pair| pair[0].at < pair[1].at));
    }

    #[test]
    fn merging_does_not_depend_on_which_side_is_local() {
        // 同じ時刻の履歴は本文の順に並べ、切り詰めで落とす履歴も、どちらを手元にしても同じ
        let count = MAX_MERGED_ENTRIES as u64 * 3 / 5;
        let side = |name: &str| History {
            entries: (1..=count)
                .map(|at| Entry {
                    text: format!("{name}{at:06}"),
                    at,
                })
                .collect(),
            ..History::default()
        };
        let left = side("a").apply(
            &HistoryOp::Pin {
                text: "a000001".into(),
            },
            count + 1,
        );
        let right = side("b").apply(
            &HistoryOp::Pin {
                text: "b000001".into(),
            },
            count + 2,
        );
        assert_eq!(merge(&left, &right), merge(&right, &left));
        let merged = merge(&side("a"), &side("b"));
        assert_eq!(merged, merge(&side("b"), &side("a")));
        assert_eq!(merged.entries.len(), MAX_MERGED_ENTRIES);
        // 時刻、同じ時刻なら本文の順に並べたうちの、新しい方の上限の件数を残す
        let mut all: Vec<Entry> = side("a")
            .entries
            .into_iter()
            .chain(side("b").entries)
            .collect();
        all.sort_by(|a, b| (a.at, &a.text).cmp(&(b.at, &b.text)));
        assert_eq!(merged.entries, all[all.len() - MAX_MERGED_ENTRIES..]);
        // 混ぜた結果は、どのデバイスの手元と混ぜ直しても変わらない
        assert_eq!(merge(&side("a").truncated(50), &merged), merged);
        assert_eq!(merge(&merged, &merged), merged);
    }

    #[test]
    fn merging_drops_entries_without_a_time() {
        // このアプリは時刻を 1 以上で書くので、時刻が 0 の履歴は手で書いたファイルにしか無い
        assert_eq!(
            merge(&history(&[("a", 10)], 0), &history(&[("b", 0)], 0)),
            history(&[("a", 10)], 0)
        );
    }

    #[test]
    fn saving_after_merge_keeps_merged_entries_and_obeys_deletions() {
        let file = merge(&history(&[("a", 10)], 0), &history(&[("b", 800)], 700));
        let next = file.apply(&HistoryOp::Record { text: "c".into() }, 500);
        assert_eq!(next, history(&[("b", 800), ("c", 801)], 700));
        let file = file.without("c", 900);
        let next = file.apply(&HistoryOp::Record { text: "c".into() }, 500);
        assert_eq!(next.entries.last().unwrap().at, 901);
    }

    #[test]
    fn sets_aside_unreadable_history() {
        let dir = TempDir::new("history-set-aside");
        let path = dir.join("a1b2c3d4.json");
        let now = UNIX_EPOCH + Duration::from_secs(1_789_281_005);
        assert_eq!(set_aside(&path, now).unwrap(), None);

        fs::write(&path, r#"{"version": 3, "entries": ["draft"]}"#).unwrap();
        let backup = set_aside(&path, now).unwrap().unwrap();
        assert_eq!(backup, dir.join("a1b2c3d4.broken-20260913-063005.json"));
        assert_eq!(
            fs::read_to_string(&backup).unwrap(),
            r#"{"version": 3, "entries": ["draft"]}"#
        );
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(!path.exists());
    }

    #[test]
    fn history_size_allows_zero_and_rejects_less_than_pins() {
        assert!(validate_history_size(0, 2).is_ok());
        assert!(validate_history_size(2, 2).is_ok());
        assert_eq!(
            validate_history_size(1, 2),
            Err(format!(
                "{}2",
                crate::error_codes::HISTORY_SIZE_BELOW_PINNED
            ))
        );
    }
}
