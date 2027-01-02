//! アプリの状態と、画面からの操作。
//!
//! ADR: 保存先はデバイスの手元にあり、読み書きはすぐ終わるので、PC 版（docs/config.md「保存先を待たない」）のように裏で書かず、
//! 操作から戻る前に書く。アプリはいつ OS に止められてもよく、控えのファイルも要らない

use std::{
    collections::{HashMap, HashSet},
    fs,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use mawok_core::{
    atomic_file,
    config::{self, Config},
    device, draft_file,
    draft_window::should_clear_on_show,
    history_store::{self, History},
    history_sync::{self, Change, Queued},
    settings_files::{self, Scope},
    text,
    ui::{
        history::{DraftHistory, history_preview},
        list_filter::matches_filter,
        snippets::{filter_snippets, first_line, new_snippet, snippet_label, snippet_preview},
    },
};

use crate::{
    texts::{Wording, wording},
    transfer::{self, ImportChanges, ImportFile},
    types::*,
};

/// 設定のファイルの、OS ごとの欄の名前。ホットキーとキー操作だけが使う欄で、スマホ版は読みも書きもしない
pub(crate) const OS: &str = "phone";
/// 書きかけを残すファイル。同期の対象にならないよう、device.json と同じフォルダーに置く
const DRAFT_FILE: &str = "draft.json";

/// 書きかけ
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct SavedDraft {
    text: String,
    /// 履歴をたどっていたら、たどり始める前に書いていた内容
    behind: Option<String>,
    /// アプリを離れた時刻。離れていなければ None。UNIX のミリ秒
    left_at: Option<u64>,
}

pub(crate) struct State {
    /// 設定のファイルと `history/` を置くフォルダー。中身は PC 版の「設定の保存先」と同じ形
    pub settings_dir: PathBuf,
    /// このデバイスだけのものを置くフォルダー
    device_dir: PathBuf,
    /// このデバイスの履歴のファイル
    pub history_path: PathBuf,
    pub config: Config,
    /// 画面に出す履歴
    history: DraftHistory,
    /// ファイルに書く履歴。時刻と、消した・ピン留めした記録を持つ
    pub stored: History,
    /// 履歴のファイルを読めていない。読めるまでは、空の履歴で書き換えないよう書かない
    unread: bool,
    /// アプリを離れた時刻
    left_at: Option<u64>,
}

/// アプリの状態。起動したときに1つだけ作る
#[derive(uniffi::Object)]
pub struct Mawok {
    state: Mutex<State>,
}

pub(crate) fn now_ms() -> u64 {
    atomic_file::unix_millis(SystemTime::now()).unwrap_or_default()
}

/// 行の番号。同じ起動の間だけ同じになればよい
fn row_id(body: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    body.hash(&mut hasher);
    hasher.finish()
}

#[uniffi::export]
impl Mawok {
    /// `root` は、アプリのデータを置くフォルダー
    #[uniffi::constructor]
    pub fn open(root: String) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State::open(Path::new(&root))),
        })
    }

    /// 起動したときに入力欄に出すテキスト。離れてから設定の時間がたっていれば、書きかけを履歴に入れて空にする
    pub fn start(&self) -> String {
        let mut state = self.lock();
        let saved = state.load_draft();
        state.left_at = saved.left_at;
        if let Some(behind) = &saved.behind
            && !state.history.resume(&saved.text, behind)
        {
            // 出していた履歴がもう無いので、その前に書いていた内容に戻す
            return state.clear_if_left_long(behind).unwrap_or(behind.clone());
        }
        state.clear_if_left_long(&saved.text).unwrap_or(saved.text)
    }

    /// 前面に戻ったとき。入力欄を替えるなら、その内容を返す
    pub fn come_back(&self, current: String) -> Option<String> {
        self.lock().clear_if_left_long(&current)
    }

    /// 書きかけを残す。アプリはいつ止められてもよいので、書いている間も呼ぶ
    pub fn save_draft(&self, current: String) {
        self.lock().save_draft(&current);
    }

    /// アプリを離れるとき。書きかけと時刻を残す
    pub fn leave(&self, current: String) {
        let mut state = self.lock();
        state.left_at = Some(now_ms());
        state.save_draft(&current);
        state.save_history();
    }

    /// コピーする。クリップボードへ渡す、整えたテキストを返し、書いたままのテキストを履歴に入れる。整えた結果が空なら、
    /// クリップボードも履歴も変えないので None
    pub fn copy(&self, current: String) -> Option<String> {
        let mut state = self.lock();
        let formatted = state.config.clean_up_copy(&current);
        state.history.stop_browsing();
        if !formatted.is_empty() {
            state.history.record(&current);
            state.apply_history();
        }
        state.save_draft("");
        (!formatted.is_empty()).then(|| text::os_line_endings(&formatted).into_owned())
    }

    /// 書きかけを履歴に入れる（新規・「元に戻す」の前）。この後、入力欄は別の内容になる
    pub fn set_aside(&self, current: String) {
        self.lock().set_aside(&current);
    }

    /// 利用者が入力欄を書き換えた。履歴をたどっていたら、書き換えた内容を書きかけとして扱う
    pub fn edited(&self) {
        let mut state = self.lock();
        if state.history.is_browsing() {
            state.history.stop_browsing();
        }
    }

    /// コピーすると置き換わる範囲
    pub fn replacement_matches(&self, current: String) -> Vec<ReplacementMatch> {
        let state = self.lock();
        let matches = text::find_replacement_matches(&current, &state.config.replacements);
        let mut chars = current.chars();
        let mut utf16 =
            |count: usize| -> usize { chars.by_ref().take(count).map(char::len_utf16).sum() };
        let (mut at, mut at_utf16) = (0, 0);
        matches
            .into_iter()
            .map(|found| {
                at_utf16 += utf16(found.start - at);
                let len = utf16(found.len);
                let start = at_utf16;
                at = found.start + found.len;
                at_utf16 += len;
                ReplacementMatch {
                    start: start as u32,
                    len: len as u32,
                    to: found.to,
                }
            })
            .collect()
    }

    /// 前・次のボタンの状態
    pub fn browsing(&self) -> Browsing {
        let state = self.lock();
        Browsing {
            can_go_older: state.history.can_go_older(),
            can_go_newer: state.history.can_go_newer(),
        }
    }

    /// 1つ古い履歴。なければ None
    pub fn older(&self, current: String) -> Option<String> {
        self.lock().history.older(&current)
    }

    /// 1つ新しい履歴か、たどり始める前に書いていた内容。たどっていなければ None
    pub fn newer(&self) -> Option<String> {
        self.lock().history.newer()
    }

    /// 履歴の一覧。ピン留めを先頭に、続けて新しい順に並べる
    pub fn history_rows(&self, query: String) -> Vec<HistoryRow> {
        let state = self.lock();
        // 古い順なので、同じ本文は新しい時刻が残る
        let times: HashMap<&str, u64> = state
            .stored
            .entries
            .iter()
            .map(|entry| (entry.text.as_str(), entry.at))
            .collect();
        state
            .history
            .search_items()
            .into_iter()
            .filter(|item| matches_filter(&query, &[&item.body]))
            .map(|item| {
                let title = first_line(&item.body);
                let matched = history_preview(&item.body, &query);
                HistoryRow {
                    id: row_id(&item.body),
                    title: shorten(title),
                    preview: if matched.is_empty() {
                        shorten(second_line(&item.body))
                    } else {
                        shorten(&matched)
                    },
                    pinned: item.pinned,
                    at: times.get(item.body.as_str()).copied().unwrap_or_default(),
                }
            })
            .collect()
    }

    /// 一覧で選んだ履歴。入力欄の内容は、たどり始める前の書きかけとして覚える
    pub fn choose_history(&self, id: u64, current: String) -> Option<String> {
        let mut state = self.lock();
        let index = state
            .history
            .search_items()
            .into_iter()
            .find(|item| row_id(&item.body) == id)?
            .index;
        state.history.jump(index, &current)
    }

    /// 履歴から1件を消す。消した履歴を入力欄に出していたら、替わりに出す、たどり始める前の書きかけを返す
    pub fn delete_history(&self, id: u64) -> Option<String> {
        let mut state = self.lock();
        let text = state.history_text(id)?;
        let draft = state.history.delete_text(&text);
        state.apply_history();
        // 間の履歴が無くなって続いた同じ本文を、1つにまとめる
        draft.or(state.reload_history())
    }

    /// ピン留めを切り替える。件数の上限まで留めていて、留められなければ false
    pub fn toggle_pin(&self, id: u64) -> bool {
        let mut state = self.lock();
        let Some(text) = state.history_text(id) else {
            return false;
        };
        let changed = state.history.toggle_pin_text(&text);
        state.apply_history();
        changed
    }

    /// 履歴をすべて消す。ピン留めした履歴は残す。消した履歴を入力欄に出していたら、替わりに出す、たどり始める前の書きかけを返す
    pub fn clear_history(&self) -> Option<String> {
        let mut state = self.lock();
        state.change_history([Change::Clear {
            always: true,
            pins: false,
        }]);
        state.reload_history()
    }

    /// 開いたファイルの中身。書きかけは履歴に入れる
    pub fn open_file(&self, contents: Vec<u8>, current: String) -> Result<String, MawokError> {
        let text = draft_file::decode(&contents).map_err(|_| MawokError::NotUtf8)?;
        self.lock().set_aside(&current);
        Ok(text)
    }

    /// 一覧に出す定型文
    pub fn snippet_rows(&self, query: String) -> Vec<SnippetRow> {
        let state = self.lock();
        let snippets = &state.config.snippets;
        let shown: HashSet<*const Snippet> = filter_snippets(snippets, &query)
            .into_iter()
            .map(std::ptr::from_ref)
            .collect();
        snippets
            .iter()
            .enumerate()
            .filter(|(_, snippet)| snippet.enabled && shown.contains(&std::ptr::from_ref(*snippet)))
            .map(|(index, snippet)| SnippetRow {
                index: index as u32,
                label: shorten(snippet_label(snippet)),
                preview: shorten(snippet_preview(snippet)),
                body: snippet.body.clone(),
            })
            .collect()
    }

    /// テキストを定型文に登録する。同じ本文の定型文がもうあれば、足さずに false を返す
    pub fn register_snippet(&self, name: String, body: String) -> Result<bool, MawokError> {
        let mut state = self.lock();
        if state.config.snippets.iter().any(|row| row.body == body) {
            return Ok(false);
        }
        let mut config = state.config.clone();
        config.snippets.push(new_snippet(name.trim(), &body));
        state.save_config(config)?;
        Ok(true)
    }

    pub fn settings(&self) -> Settings {
        Settings::of(&self.lock().config)
    }

    /// 設定を変えて保存する。保存できなければ、前の設定のままにする。履歴の件数が減って、入力欄に出していた履歴が無くなったら、
    /// 替わりに出す、たどり始める前の書きかけを返す
    pub fn save_settings(&self, settings: Settings) -> Result<Option<String>, MawokError> {
        let mut state = self.lock();
        let config = settings.applied_to(&state.config);
        let pinned = state.stored.pinned_texts().len();
        history_store::validate_history_size(config.text_history_size, pinned).map_err(|_| {
            MawokError::HistorySizeBelowPinned {
                pinned: pinned as u32,
            }
        })?;
        state.save_config(config)
    }

    /// 設定と履歴のファイルをまとめた ZIP を `path` に作る
    pub fn export(&self, path: String) -> Result<(), MawokError> {
        let mut state = self.lock();
        // 履歴を読めていないまま、履歴のない ZIP を作らない
        state.write_history()?;
        transfer::export(&state, Path::new(&path))
    }

    /// インポートすると変わるもの
    pub fn import_changes(&self, file: &ImportFile, lang: Lang) -> ImportChanges {
        transfer::changes(&self.lock(), file, lang)
    }

    /// インポートする。設定・定型文・置き換え辞書は置き換え、履歴は今ある履歴と混ぜる。入力欄に出していた履歴が無くなったら、
    /// 替わりに出す、たどり始める前の書きかけを返す
    pub fn import(&self, file: &ImportFile) -> Result<Option<String>, MawokError> {
        let mut state = self.lock();
        state.write_history()?;
        let merged = transfer::merged(&state, file);
        // 履歴を先に書く。書けなければ何も変えず、設定を書けなければ履歴を元に戻す
        let before = std::mem::replace(&mut state.stored, merged.history);
        let written = state
            .write_history()
            .and_then(|()| transfer::write_settings(&mut state, file, &merged.config));
        if let Err(error) = written {
            state.stored = before;
            state.save_history();
            return Err(error);
        }
        Ok(state.reload_history())
    }
}

impl Mawok {
    /// ほかの操作が途中で止まっても、以降の操作を受けられるようにする
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 保存するファイルの中身
#[uniffi::export]
pub fn file_contents(current: String) -> Vec<u8> {
    draft_file::encode(&current)
}

/// 保存するファイルの、初めに入れておく名前
#[uniffi::export]
pub fn suggested_name(current: String, lang: Lang) -> String {
    let untitled = wording(Wording::Untitled, lang);
    draft_file::suggested_name(&current, &untitled)
}

/// 一覧の1行に出す長さ。長い1行の履歴を、そのまま渡さないため
fn shorten(line: &str) -> String {
    const MAX_CHARS: usize = 200;
    line.trim().chars().take(MAX_CHARS).collect()
}

/// 見出し（最初の空でない行）の次の、空でない行。なければ空文字
fn second_line(body: &str) -> &str {
    body.lines()
        .filter(|line| !line.trim().is_empty())
        .nth(1)
        .unwrap_or("")
}

impl State {
    fn open(root: &Path) -> Self {
        let settings_dir = root.join("settings");
        let device_dir = root.join("device");
        for dir in [&settings_dir, &device_dir] {
            if let Err(error) = fs::create_dir_all(dir) {
                log::warn!("couldn't make a data folder: {error}");
            }
        }
        let device_path = device_dir.join(device::FILE_NAME);
        let mut device = device::load_or_recover(&device_path);
        match device::ensure_id(&mut device) {
            Ok(false) => {}
            Ok(true) => {
                if let Err(error) = device::save(&device_path, &device) {
                    log::warn!("couldn't save the device settings: {error}");
                }
            }
            Err(error) => {
                log::warn!("couldn't make the device id: {error}");
                device.id = "phone".into();
            }
        }
        set_aside_unreadable(&settings_dir);
        let history_path = history_store::path_in(&settings_dir, &device.id);
        let config =
            settings_files::load_config(&settings_dir, OS, &device, &Config::default()).config;
        let mut state = Self {
            history: DraftHistory::new(config.text_history_size.into()),
            settings_dir,
            device_dir,
            history_path,
            config,
            stored: History::default(),
            unread: true,
            left_at: None,
        };
        state.read_history();
        state
    }

    /// 履歴のファイルを読む。読めるまでの間に覚えた履歴があれば混ぜる
    fn read_history(&mut self) {
        match history_sync::sync(&self.history_path, self.size(), &[], false) {
            Ok(history) => {
                self.stored = history_store::merge(&history, &self.stored).truncated(self.size());
                self.unread = false;
                if let Some(behind) = self.reload_history() {
                    self.history.set_aside(&behind);
                    self.apply_history();
                }
            }
            Err(error) => log::warn!("couldn't read the history: {error}"),
        }
    }

    fn size(&self) -> usize {
        self.config.text_history_size.into()
    }

    /// 入力欄に出している履歴と、たどり始める前に書いていた内容
    fn browsing(&self) -> Option<(String, String)> {
        let shown = self.history.shown()?.to_owned();
        Some((shown, self.history.draft_behind()?.to_owned()))
    }

    /// 画面の履歴を、ファイルの履歴に揃える。たどっていた位置は保つ。出していた履歴が無くなっていたら、替わりに入力欄に出す、
    /// たどり始める前に書いていた内容を返す
    #[must_use]
    fn reload_history(&mut self) -> Option<String> {
        let browsing = self.browsing();
        self.history.stop_browsing();
        self.history.resize(self.size());
        self.history
            .reload(self.stored.texts(), self.stored.pinned_texts());
        let (shown, behind) = browsing?;
        (!self.history.resume(&shown, &behind)).then_some(behind)
    }

    /// 画面の履歴に行った操作を、ファイルの履歴にも当てて書く
    fn apply_history(&mut self) {
        let changes = self.history.take_ops().into_iter().map(Change::from);
        self.change_history(changes.collect::<Vec<_>>());
    }

    fn change_history(&mut self, changes: impl IntoIterator<Item = Change>) {
        let at = now_ms();
        let queue: Vec<Queued> = changes
            .into_iter()
            .map(|change| Queued {
                change,
                at,
                late: false,
                id: 0,
            })
            .collect();
        if queue.is_empty() {
            return;
        }
        let stored = std::mem::take(&mut self.stored);
        self.stored = history_sync::apply_all(stored, &queue).truncated(self.size());
        self.save_history();
    }

    /// 履歴をファイルに書く。書けなくても、次の操作かアプリを離れるときに、全体を書き直す
    fn save_history(&mut self) {
        let _ = self.write_history();
    }

    fn write_history(&mut self) -> Result<(), MawokError> {
        if self.unread {
            self.read_history();
            if self.unread {
                return Err(MawokError::Io);
            }
        }
        history_store::save(&self.history_path, &self.stored).map_err(|error| {
            log::warn!("couldn't save the history: {error}");
            MawokError::Io
        })
    }

    fn history_text(&self, id: u64) -> Option<String> {
        self.history
            .search_items()
            .into_iter()
            .map(|item| item.body)
            .find(|body| row_id(body) == id)
    }

    fn set_aside(&mut self, current: &str) {
        self.history.set_aside(current);
        self.apply_history();
        self.save_draft("");
    }

    fn clear_if_left_long(&mut self, current: &str) -> Option<String> {
        let left_at = self.left_at.take()?;
        let clear_after = self.config.clear_text_after.duration();
        if should_clear_on_show(Some(left_at), clear_after, now_ms()) {
            self.set_aside(current);
            return Some(String::new());
        }
        // 離れた時刻をファイルからも消す。残すと、この後で急に止まったとき、次の起動で、離れていた時間を長く数える
        self.save_draft(current);
        None
    }

    fn load_draft(&self) -> SavedDraft {
        fs::read_to_string(self.device_dir.join(DRAFT_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save_draft(&mut self, current: &str) {
        let draft = SavedDraft {
            text: current.into(),
            behind: self.history.draft_behind().map(str::to_owned),
            left_at: self.left_at,
        };
        let text = serde_json::to_string(&draft).expect("a draft serializes");
        let path = self.device_dir.join(DRAFT_FILE);
        if let Err(error) = atomic_file::write_private_unsynced(&path, text.as_bytes()) {
            log::warn!("couldn't save the draft: {error}");
        }
    }

    /// 今の設定から変えた項目を、ファイルに書く
    pub fn write_config(&mut self, config: &Config) -> Result<(), MawokError> {
        settings_files::write(
            &self.settings_dir,
            OS,
            config::key::IN_FILES,
            Scope::Changed(&config::file_entries(&self.config)),
            &config::file_entries(config),
        )
        .map_err(|error| {
            log::warn!("couldn't save the settings: {error}");
            MawokError::Io
        })?;
        self.config = config.clone();
        Ok(())
    }

    /// 設定を保存し、履歴の件数を変えたら履歴にも当てる。返すものは `reload_history` と同じ
    fn save_config(&mut self, config: Config) -> Result<Option<String>, MawokError> {
        let resized = config.text_history_size != self.config.text_history_size;
        self.write_config(&config)?;
        if !resized {
            return Ok(None);
        }
        if self.size() == 0 {
            self.change_history([Change::Clear {
                always: true,
                pins: true,
            }]);
        } else {
            self.stored = std::mem::take(&mut self.stored).truncated(self.size());
            self.save_history();
        }
        Ok(self.reload_history())
    }
}

/// 中身を読めない設定のファイルを、別の名前に退ける。PC 版と違い、利用者がファイルを直せないので、残すとずっと保存できない
fn set_aside_unreadable(settings_dir: &Path) {
    for (name, error) in settings_files::read(settings_dir, OS).unreadable {
        log::warn!("couldn't read the settings file {name}: {error}");
        let path = settings_dir.join(name);
        let moved =
            atomic_file::back_up(&path, SystemTime::now()).and_then(|_| atomic_file::remove(&path));
        if let Err(error) = moved {
            log::warn!("couldn't set it aside: {error}");
        }
    }
}
