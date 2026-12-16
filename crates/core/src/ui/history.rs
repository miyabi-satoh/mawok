//! src/lib/history.svelte.ts と src/lib/history-search.ts に対応する。Tauri 版がある間は両方を一緒に変更する。
//! テキストの履歴と検索の一覧を扱う。

use super::{
    keys::{has_no_modifiers, is_ime_key, KeyEvent},
    list_filter::matches_filter,
    snippets::{first_line, NamedText},
};
use crate::{config::DEFAULT_DRAFT_HISTORY_SIZE, history_store::HistoryOp};
use std::collections::HashSet;

/// 検索の一覧の1件。名前の無い定型文と同じ形にし、index は履歴を選ぶ位置として使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryItem {
    /// 定型文と同じ形にするための空の名前。
    pub name: String,
    /// 履歴の本文。
    pub body: String,
    /// DraftHistory::jump に渡す位置。
    pub index: usize,
    /// 本文がピン留めされているか。
    pub pinned: bool,
}

impl NamedText for HistoryItem {
    fn name(&self) -> &str {
        &self.name
    }

    fn body(&self) -> &str {
        &self.body
    }
}

/// 検索の一覧に出す履歴。entries は古い順。新しいものから並べ、同じ本文は新しい方だけを残す。
pub fn history_items(entries: &[String], pinned: &HashSet<String>) -> Vec<HistoryItem> {
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for (index, body) in entries.iter().enumerate().rev() {
        if seen.insert(body) {
            items.push(HistoryItem {
                name: String::new(),
                body: body.clone(),
                index,
                pinned: pinned.contains(body),
            });
        }
    }
    items.sort_by_key(|item| !item.pinned);
    items
}

/// 検索の一覧で見出し（最初の空でない行）の下に添える行。絞り込みの語が見出しに無く、2行目より後に当たったときだけ、当たった最初の行を出す。見出しだけでは、なぜ当たったのかが分からないため。
pub fn history_preview(body: &str, query: &str) -> String {
    if query.trim().is_empty() {
        return String::new();
    }
    let label = first_line(body);
    if matches_filter(query, &[label]) {
        return String::new();
    }
    body.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .find(|line| *line != label && matches_filter(query, &[line]))
        .unwrap_or("")
        .trim()
        .into()
}

/// 履歴をたどる方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryDirection {
    /// 古い履歴へ移る。
    Older,
    /// 新しい履歴へ移る。
    Newer,
}

/// 履歴を移るキーか。修飾キーを押しているときと、IME の変換中は対象外にする。
pub fn history_direction(event: &KeyEvent) -> Option<HistoryDirection> {
    if is_ime_key(event) || !has_no_modifiers(event) {
        return None;
    }
    match event.key.as_str() {
        "ArrowUp" => Some(HistoryDirection::Older),
        "ArrowDown" => Some(HistoryDirection::Newer),
        _ => None,
    }
}

/// 下書きの履歴。コピーして隠した下書きを覚え、履歴の本文は Rust 側でディスクにも保存する。
pub struct DraftHistory {
    entries: Vec<String>,
    index: Option<usize>,
    pinned: HashSet<String>,
    draft: String,
    size: usize,
    recorded: Option<Vec<String>>,
    reloaded: Option<Vec<String>>,
    ops: Vec<HistoryOp>,
}

impl Default for DraftHistory {
    fn default() -> Self {
        Self::new(DEFAULT_DRAFT_HISTORY_SIZE as usize)
    }
}

impl DraftHistory {
    /// 履歴の件数を決めて作る。
    pub fn new(size: usize) -> Self {
        Self {
            entries: vec![],
            index: None,
            pinned: HashSet::new(),
            draft: String::new(),
            size,
            recorded: None,
            reloaded: None,
            ops: vec![],
        }
    }

    /// 覚えている履歴があるか。
    pub fn has_entries(&self) -> bool {
        !self.entries.is_empty()
    }

    /// 履歴をたどっている途中か。入力欄には呼び出した履歴がそのまま出ている（書き換えるとたどるのをやめるため）。
    pub fn is_browsing(&self) -> bool {
        self.index.is_some()
    }

    /// 1つ古い履歴へ移れるか。たどっていなければ、覚えている履歴があれば移れる。
    pub fn can_go_older(&self) -> bool {
        self.index
            .map_or(!self.entries.is_empty(), |index| index > 0)
    }

    /// 1つ新しい方へ移れるか。たどっている途中なら、いちばん新しい履歴の先（打っていた内容）まで移れる。
    pub fn can_go_newer(&self) -> bool {
        self.index.is_some()
    }

    /// 本文がピン留めされているか。
    pub fn is_pinned(&self, text: &str) -> bool {
        self.pinned.contains(text)
    }

    /// 出している履歴がピン留めされているか。
    pub fn current_pinned(&self) -> bool {
        self.index
            .is_some_and(|index| self.is_pinned(&self.entries[index]))
    }

    /// 出している履歴のピン留めを切り替えられるか。
    pub fn can_pin(&self) -> bool {
        self.index.is_some() && (self.current_pinned() || self.pinned.len() < self.size)
    }

    /// ピン留めできる件数の上限。
    pub fn pin_limit(&self) -> usize {
        self.size
    }

    /// 出している履歴のピン留めを切り替え、変更できたかを返す。
    pub fn toggle_pin(&mut self) -> bool {
        if !self.can_pin() {
            return false;
        }
        if let Some(index) = self.index {
            let text = self.entries[index].clone();
            if self.pinned.remove(&text) {
                self.ops.push(HistoryOp::Unpin { text });
            } else {
                self.pinned.insert(text.clone());
                self.ops.push(HistoryOp::Pin { text });
            }
            true
        } else {
            false
        }
    }

    /// 件数を変える。減らしたら、その場で古いものから忘れる。
    pub fn resize(&mut self, size: usize) -> bool {
        let changed = self.size != size || self.entries.len() > size;
        self.size = size;
        if self.entries.len() > size {
            if size == 0 {
                self.pinned.clear();
            }
            self.entries = self.fit(&self.entries);
            self.stop_browsing();
        }
        changed
    }

    /// コピーした下書きを覚える。直前に覚えたものと同じなら足さない。
    pub fn record(&mut self, text: &str) -> bool {
        self.stop_browsing();
        if self.size == 0 || self.entries.last().is_some_and(|entry| entry == text) {
            return false;
        }
        let mut entries = self.entries.clone();
        entries.push(text.into());
        self.entries = self.fit(&entries);
        if let Some(recorded) = &mut self.recorded {
            recorded.push(text.into());
        }
        self.ops.push(HistoryOp::Record { text: text.into() });
        true
    }

    /// 入力欄を空から始めるときに、書きかけを覚える。たどっている途中なら、たどり始める前に打っていた内容を覚える。空白だけのものは覚えない。覚えて保存が要るかを返す。
    pub fn set_aside(&mut self, current: &str) -> bool {
        let draft = if self.index.is_none() {
            current.to_string()
        } else {
            self.draft.clone()
        };
        self.stop_browsing();
        !draft.trim().is_empty() && self.record(&draft)
    }

    /// 出している履歴を消す。同じ本文はすべて消し、たどるのをやめる。たどり始める前に打っていた内容を返す（入力欄をそれに戻す）。たどっていなければ None。
    pub fn delete(&mut self) -> Option<String> {
        let index = self.index?;
        let text = self.entries[index].clone();
        let draft = self.draft.clone();
        self.entries.retain(|entry| entry != &text);
        if let Some(entries) = &mut self.reloaded {
            entries.retain(|entry| entry != &text);
        }
        if let Some(entries) = &mut self.recorded {
            entries.retain(|entry| entry != &text);
        }
        self.pinned.remove(&text);
        self.ops.push(HistoryOp::Delete { text });
        self.stop_browsing();
        Some(draft)
    }

    /// まだ保存していない操作があるか。
    pub fn has_pending_ops(&self) -> bool {
        !self.ops.is_empty()
    }

    /// まだ保存していない操作を取り出す。保存に失敗したら restore_ops で前に戻す。
    pub fn take_ops(&mut self) -> Vec<HistoryOp> {
        std::mem::take(&mut self.ops)
    }

    /// 保存に失敗した操作を、まだ保存していない操作の前に戻す。
    pub fn restore_ops(&mut self, mut ops: Vec<HistoryOp>) {
        ops.append(&mut self.ops);
        self.ops = ops;
    }

    /// ほかのデバイスの履歴を混ぜて替わった履歴を読み直している途中か。読み直しが終わるまで保存を待つ。
    pub fn is_reloading(&self) -> bool {
        self.recorded.is_some()
    }

    /// ほかのデバイスの履歴を混ぜて替わった履歴の読み直しを始める。
    pub fn begin_reload(&mut self) {
        self.recorded.get_or_insert_with(Vec::new);
    }

    /// 読み直せなかった。今の一覧のまま続ける。
    pub fn cancel_reload(&mut self) {
        self.recorded = None;
    }

    /// 読み直した履歴に入れ替える。読み直している間に覚えたものは、新しい方として後ろに残す。
    /// たどっている途中なら、出している履歴の位置がずれないよう、たどり終えてから入れ替える。読み直している間に覚えたものがあって、保存が要るかを返す。
    pub fn finish_reload(&mut self, mut entries: Vec<String>, pinned: Vec<String>) -> bool {
        self.set_pins(pinned);
        let recorded = self.recorded.take().unwrap_or_default();
        for op in &self.ops {
            match op {
                HistoryOp::Record { text } => entries.push(text.clone()),
                HistoryOp::Delete { text } => entries.retain(|entry| entry != text),
                _ => {}
            }
        }
        self.reloaded = Some(entries);
        if self.index.is_none() {
            self.apply_reloaded();
        }
        !recorded.is_empty()
    }

    fn apply_reloaded(&mut self) {
        if let Some(entries) = self.reloaded.take() {
            self.entries = self.fit(&entries);
        }
    }

    fn fit(&self, entries: &[String]) -> Vec<String> {
        let mut fitted = Vec::new();
        for entry in entries {
            if fitted.last() != Some(entry) {
                fitted.push(entry.clone());
            }
        }
        if self.size == 0 {
            return vec![];
        }
        let pins: HashSet<_> = fitted
            .iter()
            .filter(|entry| self.pinned.contains(*entry))
            .cloned()
            .collect();
        let mut slots = self.size.saturating_sub(pins.len());
        let mut seen = HashSet::new();
        fitted.reverse();
        fitted.retain(|entry| {
            if pins.contains(entry) {
                seen.insert(entry.clone())
            } else if slots > 0 {
                slots -= 1;
                true
            } else {
                false
            }
        });
        fitted.reverse();
        fitted
    }

    fn set_pins(&mut self, pinned: Vec<String>) {
        let mut pins: HashSet<_> = pinned.into_iter().collect();
        for op in &self.ops {
            match op {
                HistoryOp::Pin { text } => {
                    pins.insert(text.clone());
                }
                HistoryOp::Unpin { text } | HistoryOp::Delete { text } => {
                    pins.remove(text);
                }
                _ => {}
            }
        }
        self.pinned = pins;
    }

    /// ディスクから読んだ履歴を入れる。読み込み前に record されたものは新しい方として後ろに残す。
    pub fn load(&mut self, mut entries: Vec<String>, pinned: Vec<String>) {
        self.set_pins(pinned);
        entries.extend(self.entries.clone());
        self.entries = self.fit(&entries);
        self.stop_browsing();
    }

    /// 履歴をすべて消す。
    pub fn clear(&mut self) {
        self.entries.retain(|entry| self.pinned.contains(entry));
        self.ops.clear();
        self.reloaded = None;
        if let Some(recorded) = &mut self.recorded {
            recorded.clear();
        }
        self.stop_browsing();
    }

    /// 今の履歴。古いものから順に返す。たどり終えるのを待っている読み直した履歴があれば、そちらを返す。
    pub fn entries(&self) -> Vec<String> {
        self.fit(self.reloaded.as_ref().unwrap_or(&self.entries))
    }

    /// 1つ古い履歴を返す。それより古いものがなければ None。たどり始めるときは、今の入力欄の中身を覚えておく。
    pub fn older(&mut self, current: &str) -> Option<String> {
        let index = match self.index {
            None => {
                if self.entries.is_empty() {
                    return None;
                }
                self.draft = current.into();
                self.entries.len() - 1
            }
            Some(0) => return None,
            Some(index) => index - 1,
        };
        self.index = Some(index);
        Some(self.entries[index].clone())
    }

    /// 1つ新しい履歴を返す。いちばん新しいものの先では、たどり始める前の内容を返してたどるのをやめる。たどっていなければ None。
    pub fn newer(&mut self) -> Option<String> {
        let index = self.index?;
        if index == self.entries.len() - 1 {
            let draft = self.draft.clone();
            self.stop_browsing();
            Some(draft)
        } else {
            self.index = Some(index + 1);
            Some(self.entries[index + 1].clone())
        }
    }

    /// 検索の一覧に出す履歴。
    pub fn search_items(&self) -> Vec<HistoryItem> {
        history_items(&self.entries, &self.pinned)
    }

    /// 検索の一覧で選んだ履歴へ移る。上下キーで出したときと同じく、たどり始めるときは今の入力欄の中身を覚えておき、そこから上下キーで前後の履歴へ移れる。位置が一覧の外なら None。
    pub fn jump(&mut self, index: usize, current: &str) -> Option<String> {
        let entry = self.entries.get(index)?.clone();
        if self.index.is_none() {
            self.draft = current.into();
        }
        self.index = Some(index);
        Some(entry)
    }

    /// たどるのをやめる。出した履歴を書き換えたときは、書き換えた内容を今の書きかけとして扱う。
    pub fn stop_browsing(&mut self) {
        self.index = None;
        self.draft.clear();
        self.apply_reloaded();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_newest_first_and_deduplicates_by_body() {
        let entries = vec![
            "git status".into(),
            "git diff".into(),
            "git status".into(),
            "git log".into(),
        ];
        assert_eq!(
            history_items(&entries, &HashSet::new()),
            vec![
                HistoryItem {
                    name: "".into(),
                    body: "git log".into(),
                    index: 3,
                    pinned: false
                },
                HistoryItem {
                    name: "".into(),
                    body: "git status".into(),
                    index: 2,
                    pinned: false
                },
                HistoryItem {
                    name: "".into(),
                    body: "git diff".into(),
                    index: 1,
                    pinned: false
                }
            ]
        );
    }

    #[test]
    fn puts_pinned_items_first() {
        let entries = vec!["P".into(), "A".into(), "B".into()];
        let pinned = HashSet::from(["P".into()]);
        assert_eq!(
            history_items(&entries, &pinned)
                .iter()
                .map(|item| item.body.as_str())
                .collect::<Vec<_>>(),
            vec!["P", "B", "A"]
        );
    }

    #[test]
    fn previews_matching_line_only_if_label_does_not_match() {
        let body = "コミットして\n\n  git push origin main\nPR を作る";
        for (query, expected) in [
            ("", ""),
            ("コミット", ""),
            ("PUSH", "git push origin main"),
            ("PR", "PR を作る"),
        ] {
            assert_eq!(history_preview(body, query), expected);
        }
    }

    fn strings(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).into()).collect()
    }

    fn rec(texts: &[&str]) -> DraftHistory {
        let mut h = DraftHistory::new(5);
        for t in texts {
            h.record(t);
        }
        h.take_ops();
        h
    }

    #[test]
    fn keeps_pins_and_sends_only_delete_when_removing() {
        let mut h = DraftHistory::new(3);
        h.load(strings(&["P", "A", "B"]), vec![]);
        assert!(!h.toggle_pin());
        h.jump(0, "");
        assert!(h.toggle_pin());
        let ops = h.take_ops();
        h.restore_ops(ops);
        assert_eq!(h.take_ops(), vec![HistoryOp::Pin { text: "P".into() }]);
        h.record("C");
        assert_eq!(h.entries(), strings(&["P", "B", "C"]));
        h.take_ops();
        h.jump(0, "");
        h.delete();
        let ops = h.take_ops();
        assert_eq!(ops, vec![HistoryOp::Delete { text: "P".into() }]);
        h.restore_ops(ops.clone());
        assert_eq!(h.take_ops(), ops);
    }

    #[test]
    fn cannot_pin_when_pin_limit_is_full() {
        let mut h = DraftHistory::new(1);
        h.load(strings(&["Q"]), vec![]);
        h.jump(0, "");
        h.begin_reload();
        h.finish_reload(strings(&["P"]), strings(&["P"]));
        assert!(!h.can_pin());
        assert!(!h.toggle_pin());
    }

    #[test]
    fn navigates_from_newest_to_oldest_and_back_to_draft() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.record("git diff");
        assert_eq!(h.older("書きかけ").as_deref(), Some("git diff"));
        assert_eq!(h.older("git diff").as_deref(), Some("git status"));
        assert_eq!(h.newer().as_deref(), Some("git diff"));
        assert_eq!(h.newer().as_deref(), Some("書きかけ"));
        assert_eq!(h.newer(), None);
    }

    #[test]
    fn cannot_go_past_oldest() {
        let mut h = DraftHistory::default();
        h.record("git status");
        assert_eq!(h.older("").as_deref(), Some("git status"));
        assert_eq!(h.older("git status"), None);
        assert_eq!(h.newer().as_deref(), Some(""));
    }

    #[test]
    fn empty_history_does_not_remember_draft() {
        let mut h = DraftHistory::default();
        assert_eq!(h.older("書きかけ"), None);
        assert_eq!(h.newer(), None);
    }

    #[test]
    fn does_not_add_consecutive_duplicate() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.record("git status");
        assert_eq!(h.older("").as_deref(), Some("git status"));
        assert_eq!(h.older("git status"), None);
    }

    #[test]
    fn adds_nonconsecutive_duplicate() {
        let mut h = DraftHistory::default();
        for t in ["git status", "git diff", "git status"] {
            h.record(t);
        }
        for t in ["git status", "git diff", "git status"] {
            assert_eq!(h.older("").as_deref(), Some(t));
        }
    }

    #[test]
    fn forgets_oldest_over_limit() {
        let mut h = DraftHistory::new(2);
        for t in ["1", "2", "3"] {
            h.record(t);
        }
        assert_eq!(h.older("").as_deref(), Some("3"));
        assert_eq!(h.older("").as_deref(), Some("2"));
        assert_eq!(h.older(""), None);
    }

    #[test]
    fn zero_size_does_not_record() {
        let mut h = DraftHistory::new(0);
        h.record("git status");
        assert_eq!(h.older(""), None);
    }

    #[test]
    fn shrinking_forgets_oldest_and_stops_browsing() {
        let mut h = DraftHistory::default();
        for t in ["1", "2", "3"] {
            h.record(t);
        }
        assert_eq!(h.older("書きかけ").as_deref(), Some("3"));
        h.resize(1);
        assert_eq!(h.newer(), None);
        assert_eq!(h.older("").as_deref(), Some("3"));
        assert_eq!(h.older(""), None);
    }

    #[test]
    fn growing_keeps_entries() {
        let mut h = DraftHistory::new(2);
        h.record("1");
        h.record("2");
        h.resize(5);
        assert_eq!(h.older("").as_deref(), Some("2"));
        assert_eq!(h.older("").as_deref(), Some("1"));
    }

    #[test]
    fn stop_browsing_forgets_draft_and_restarts_from_newest() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.record("git diff");
        assert_eq!(h.older("書きかけ").as_deref(), Some("git diff"));
        assert_eq!(h.older("").as_deref(), Some("git status"));
        h.stop_browsing();
        assert_eq!(h.newer(), None);
        assert_eq!(h.older("直した内容").as_deref(), Some("git diff"));
        assert_eq!(h.newer().as_deref(), Some("直した内容"));
    }

    #[test]
    fn recording_stops_browsing() {
        let mut h = DraftHistory::default();
        h.record("git status");
        assert_eq!(h.older("書きかけ").as_deref(), Some("git status"));
        h.record("git diff");
        assert_eq!(h.newer(), None);
        assert_eq!(h.older("").as_deref(), Some("git diff"));
    }

    #[test]
    fn loads_saved_history() {
        let mut h = DraftHistory::default();
        h.load(strings(&["古い下書き", "新しい下書き"]), vec![]);
        assert_eq!(h.older("").as_deref(), Some("新しい下書き"));
        assert_eq!(h.older("").as_deref(), Some("古い下書き"));
    }

    #[test]
    fn retains_preload_records_after_loaded_entries() {
        let mut h = DraftHistory::default();
        h.record("読み込み前");
        h.load(strings(&["保存済み"]), vec![]);
        assert_eq!(h.older("").as_deref(), Some("読み込み前"));
        assert_eq!(h.older("").as_deref(), Some("保存済み"));
    }

    #[test]
    fn limits_loaded_entries() {
        let mut h = DraftHistory::new(2);
        h.load(strings(&["1", "2", "3"]), vec![]);
        assert_eq!(h.older("").as_deref(), Some("3"));
        assert_eq!(h.older("").as_deref(), Some("2"));
        assert_eq!(h.older(""), None);
    }

    #[test]
    fn zero_size_does_not_load_entries() {
        let mut h = DraftHistory::new(0);
        h.load(strings(&["保存済み"]), vec![]);
        assert!(!h.has_entries());
        assert_eq!(h.older(""), None);
    }

    #[test]
    fn sets_aside_nonblank_draft() {
        let mut h = DraftHistory::default();
        assert!(!h.set_aside("  \n"));
        assert!(h.set_aside("書きかけ"));
        assert_eq!(h.entries(), strings(&["書きかけ"]));
    }

    #[test]
    fn sets_aside_original_draft_while_browsing() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.older("書きかけ");
        assert!(h.set_aside("git status"));
        assert_eq!(h.entries(), strings(&["git status", "書きかけ"]));
        assert!(!h.is_browsing());
    }

    #[test]
    fn delete_removes_all_equal_text_and_returns_draft() {
        let mut h = DraftHistory::default();
        for t in ["git status", "git diff", "git status"] {
            h.record(t);
        }
        h.older("書きかけ");
        assert_eq!(h.delete().as_deref(), Some("書きかけ"));
        assert_eq!(h.entries(), strings(&["git diff"]));
        assert!(!h.is_browsing());
        assert_eq!(
            h.take_ops().last(),
            Some(&HistoryOp::Delete {
                text: "git status".into()
            })
        );
        assert!(h.take_ops().is_empty());
    }

    #[test]
    fn delete_does_nothing_when_not_browsing() {
        let mut h = DraftHistory::default();
        h.record("git status");
        assert_eq!(h.delete(), None);
        assert_eq!(h.entries(), strings(&["git status"]));
    }

    #[test]
    fn unsaved_delete_applies_to_reload() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.older("");
        h.delete();
        h.begin_reload();
        h.finish_reload(strings(&["git status", "git log"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log"]));
    }

    #[test]
    fn unsaved_delete_wins_over_pin_on_reload() {
        let mut h = DraftHistory::default();
        h.record("P");
        h.take_ops();
        h.older("");
        h.toggle_pin();
        h.delete();
        h.begin_reload();
        h.finish_reload(strings(&["P"]), strings(&["P"]));
        assert!(h.entries().is_empty());
        assert!(!h.is_pinned("P"));
    }

    #[test]
    fn keeps_unsaved_record_after_delete_before_reload() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.record("git log");
        h.older("");
        h.older("");
        h.delete();
        h.record("git status");
        h.begin_reload();
        h.finish_reload(strings(&["git status", "git log"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log", "git status"]));
    }

    #[test]
    fn keeps_record_after_delete_during_reload() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.older("");
        h.delete();
        h.begin_reload();
        h.record("git status");
        h.finish_reload(strings(&["git status", "git log"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log", "git status"]));
    }

    #[test]
    fn empty_history_cannot_go_either_direction() {
        let h = DraftHistory::default();
        assert!(!h.has_entries());
        assert!(!h.can_go_older());
        assert!(!h.can_go_newer());
    }

    #[test]
    fn navigation_availability_changes_while_browsing() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.record("git diff");
        assert!(h.has_entries());
        assert!(h.can_go_older());
        assert!(!h.can_go_newer());
        h.older("書きかけ");
        assert!(h.can_go_older());
        assert!(h.can_go_newer());
        h.older("");
        assert!(!h.can_go_older());
        assert!(h.can_go_newer());
        h.newer();
        h.newer();
        assert!(h.can_go_older());
        assert!(!h.can_go_newer());
    }

    #[test]
    fn reports_browsing_until_return_stop_or_record() {
        let mut h = DraftHistory::default();
        h.record("git status");
        assert!(!h.is_browsing());
        h.older("書きかけ");
        assert!(h.is_browsing());
        h.newer();
        assert!(!h.is_browsing());
        h.older("書きかけ");
        h.stop_browsing();
        assert!(!h.is_browsing());
        h.older("書きかけ");
        h.record("git diff");
        assert!(!h.is_browsing());
    }

    #[test]
    fn resizing_to_zero_removes_entries() {
        let mut h = DraftHistory::default();
        h.record("git status");
        h.resize(0);
        assert!(!h.has_entries());
        assert!(!h.can_go_older());
    }

    #[test]
    fn reload_replaces_entries() {
        let mut h = rec(&["git status"]);
        h.begin_reload();
        assert!(h.is_reloading());
        assert!(!h.finish_reload(strings(&["git log", "git status", "git diff"]), vec![]));
        assert!(!h.is_reloading());
        assert_eq!(h.entries(), strings(&["git log", "git status", "git diff"]));
    }

    #[test]
    fn reload_keeps_records_made_during_reload() {
        let mut h = rec(&["git status"]);
        h.begin_reload();
        h.record("git push");
        assert!(h.finish_reload(strings(&["git log", "git status"]), vec![]));
        assert_eq!(h.entries(), strings(&["git log", "git status", "git push"]));
    }

    #[test]
    fn reload_does_not_duplicate_last_entry() {
        let mut h = rec(&["git status"]);
        h.begin_reload();
        h.record("git push");
        h.finish_reload(strings(&["git status", "git push"]), vec![]);
        assert_eq!(h.entries(), strings(&["git status", "git push"]));
    }

    #[test]
    fn reload_respects_size_limit() {
        let mut h = DraftHistory::new(2);
        h.begin_reload();
        h.record("git push");
        h.finish_reload(strings(&["git log", "git status"]), vec![]);
        assert_eq!(h.entries(), strings(&["git status", "git push"]));
    }

    #[test]
    fn reload_waits_until_browsing_ends() {
        let mut h = rec(&["git status", "git diff"]);
        assert_eq!(h.older("書きかけ").as_deref(), Some("git diff"));
        h.begin_reload();
        h.finish_reload(
            strings(&["git log", "git status", "git diff", "git push"]),
            vec![],
        );
        assert_eq!(h.older("git diff").as_deref(), Some("git status"));
        assert_eq!(h.older("git status"), None);
        assert_eq!(h.newer().as_deref(), Some("git diff"));
        assert_eq!(h.newer().as_deref(), Some("書きかけ"));
        assert!(!h.is_browsing());
        assert_eq!(h.older("書きかけ").as_deref(), Some("git push"));
    }

    #[test]
    fn entries_returns_reload_while_browsing() {
        let mut h = rec(&["git status"]);
        h.older("");
        h.begin_reload();
        h.finish_reload(strings(&["git log", "git status"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log", "git status"]));
    }

    #[test]
    fn recording_while_browsing_applies_reload_first() {
        let mut h = rec(&["git status"]);
        h.older("");
        h.begin_reload();
        h.finish_reload(strings(&["git log", "git status"]), vec![]);
        h.record("git push");
        assert_eq!(h.entries(), strings(&["git log", "git status", "git push"]));
    }

    #[test]
    fn clear_during_reload_does_not_restore_previous_records() {
        let mut h = rec(&["git status"]);
        h.begin_reload();
        h.record("git push");
        h.clear();
        h.record("git pull");
        assert!(h.finish_reload(vec![], vec![]));
        assert_eq!(h.entries(), strings(&["git pull"]));
    }

    #[test]
    fn clear_while_reload_waits_discards_reloaded_entries() {
        let mut h = rec(&["git status"]);
        h.older("");
        h.begin_reload();
        h.finish_reload(strings(&["git log", "git status"]), vec![]);
        h.clear();
        assert!(h.entries().is_empty());
        assert!(!h.has_entries());
    }

    #[test]
    fn cancelled_reload_keeps_current_entries() {
        let mut h = rec(&["git status"]);
        h.begin_reload();
        h.record("git push");
        h.cancel_reload();
        assert!(!h.is_reloading());
        assert_eq!(h.entries(), strings(&["git status", "git push"]));
    }

    #[test]
    fn search_items_follow_recorded_history() {
        let mut h = DraftHistory::default();
        h.record("git status");
        assert_eq!(
            h.search_items()
                .iter()
                .map(|item| item.body.as_str())
                .collect::<Vec<_>>(),
            vec!["git status"]
        );
        h.record("git diff");
        assert_eq!(
            h.search_items()
                .iter()
                .map(|item| item.body.as_str())
                .collect::<Vec<_>>(),
            vec!["git diff", "git status"]
        );
    }

    #[test]
    fn jump_then_navigate_back_to_draft() {
        let mut h = DraftHistory::default();
        for t in ["a", "b", "c"] {
            h.record(t);
        }
        assert_eq!(h.jump(1, "書きかけ").as_deref(), Some("b"));
        assert_eq!(h.older("b").as_deref(), Some("a"));
        assert_eq!(h.newer().as_deref(), Some("b"));
        assert_eq!(h.newer().as_deref(), Some("c"));
        assert_eq!(h.newer().as_deref(), Some("書きかけ"));
    }

    #[test]
    fn jump_while_browsing_keeps_original_draft() {
        let mut h = DraftHistory::default();
        for t in ["a", "b", "c"] {
            h.record(t);
        }
        h.older("書きかけ");
        assert_eq!(h.jump(0, "c").as_deref(), Some("a"));
        for t in ["b", "c", "書きかけ"] {
            assert_eq!(h.newer().as_deref(), Some(t));
        }
    }

    #[test]
    fn jump_outside_list_does_not_browse() {
        let mut h = DraftHistory::default();
        h.record("a");
        assert_eq!(h.jump(1, ""), None);
        assert!(!h.is_browsing());
    }

    #[test]
    fn up_and_down_choose_history_direction() {
        for (key, expected) in [
            ("ArrowUp", Some(HistoryDirection::Older)),
            ("ArrowDown", Some(HistoryDirection::Newer)),
            ("ArrowLeft", None),
        ] {
            assert_eq!(
                history_direction(&KeyEvent {
                    key: key.into(),
                    ..Default::default()
                }),
                expected
            );
        }
    }

    #[test]
    fn modifiers_prevent_history_navigation() {
        for e in [
            KeyEvent {
                meta: true,
                ..Default::default()
            },
            KeyEvent {
                ctrl: true,
                ..Default::default()
            },
            KeyEvent {
                alt: true,
                ..Default::default()
            },
            KeyEvent {
                shift: true,
                ..Default::default()
            },
        ] {
            assert_eq!(
                history_direction(&KeyEvent {
                    key: "ArrowUp".into(),
                    ..e
                }),
                None
            );
        }
    }

    #[test]
    fn ime_prevents_history_navigation() {
        for key in ["ArrowUp", "ArrowDown"] {
            assert_eq!(
                history_direction(&KeyEvent {
                    key: key.into(),
                    composing: true,
                    ..Default::default()
                }),
                None
            );
        }
    }
}
