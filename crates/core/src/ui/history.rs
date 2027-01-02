//! テキストの履歴と検索の一覧を扱う。

use super::{
    keys::{has_no_modifiers, is_ime_key, KeyEvent},
    list_filter::matches_filter,
    snippets::{first_line, lines, NamedText},
};
use crate::{
    config::DEFAULT_DRAFT_HISTORY_SIZE,
    history_store::{keep_pinned, HistoryOp},
};
use std::collections::HashSet;

/// 検索の一覧の1件。名前の無い定型文と同じ形にし、index は履歴を選ぶ位置として使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryItem {
    /// 履歴の本文。
    pub body: String,
    /// DraftHistory::jump に渡す位置。
    pub index: usize,
    /// 本文がピン留めされているか。
    pub pinned: bool,
}

impl NamedText for HistoryItem {
    fn name(&self) -> &str {
        ""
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
    lines(body)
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

/// テキストの履歴。コピーして隠したテキストを覚え、履歴の本文は history_file.rs がディスクにも保存する。
pub struct DraftHistory {
    entries: Vec<String>,
    index: Option<usize>,
    pinned: HashSet<String>,
    draft: String,
    size: usize,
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

    /// ピン留めされている本文。
    pub fn pinned_texts(&self) -> Vec<String> {
        self.pinned.iter().cloned().collect()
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
        let Some(index) = self.index else {
            return false;
        };
        let text = self.entries[index].clone();
        self.toggle_pin_text(&text)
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

    /// コピーしたテキストを覚える。直前に覚えたものと同じなら足さない。
    pub fn record(&mut self, text: &str) -> bool {
        self.stop_browsing();
        if self.size == 0 || self.entries.last().is_some_and(|entry| entry == text) {
            return false;
        }
        let mut entries = self.entries.clone();
        entries.push(text.into());
        self.entries = self.fit(&entries);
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
        let text = self.entries[self.index?].clone();
        self.delete_text(&text)
    }

    /// 一覧から選んだ本文を、履歴からすべて消す。その本文を入力欄に出していたら `delete` と同じで、たどるのをやめ、たどり始める前に
    /// 打っていた内容を返す。ほかの履歴を出していたら、その履歴をたどったままにする。
    pub fn delete_text(&mut self, text: &str) -> Option<String> {
        let shown = self.index.map(|index| self.entries[index] == text);
        let before = self.index.map_or(0, |index| {
            self.entries[..index].iter().filter(|e| *e == text).count()
        });
        self.entries.retain(|entry| entry != text);
        if let Some(entries) = &mut self.reloaded {
            entries.retain(|entry| entry != text);
        }
        self.pinned.remove(text);
        self.ops.push(HistoryOp::Delete { text: text.into() });
        if shown == Some(true) {
            let draft = self.draft.clone();
            self.stop_browsing();
            return Some(draft);
        }
        self.index = self.index.map(|index| index - before);
        None
    }

    /// 一覧から選んだ本文のピン留めを切り替え、変更できたかを返す。履歴に無い本文と、件数の上限を超えるピン留めは断る。
    pub fn toggle_pin_text(&mut self, text: &str) -> bool {
        if self.pinned.remove(text) {
            self.ops.push(HistoryOp::Unpin { text: text.into() });
            return true;
        }
        if self.pinned.len() >= self.size || !self.entries.iter().any(|entry| entry == text) {
            return false;
        }
        self.pinned.insert(text.into());
        self.ops.push(HistoryOp::Pin { text: text.into() });
        true
    }

    /// 入力欄に出している履歴の本文。たどっていなければ None。
    pub fn shown(&self) -> Option<&str> {
        self.index.map(|index| self.entries[index].as_str())
    }

    /// 履歴をたどっている間の、たどり始める前に打っていた内容。たどっていなければ None。
    pub fn draft_behind(&self) -> Option<&str> {
        self.index.map(|_| self.draft.as_str())
    }

    /// 前の起動で出していた履歴 `text` を、続けてたどっている状態に戻す。`draft` は、そのとき覚えていた打ちかけの内容。
    /// 履歴から消えていれば何もせず false を返す。
    pub fn resume(&mut self, text: &str, draft: &str) -> bool {
        let Some(index) = self.entries.iter().rposition(|entry| entry == text) else {
            return false;
        };
        self.index = Some(index);
        self.draft = draft.into();
        true
    }

    /// まだ保存していない操作を取り出す。保存に失敗したら、呼んだ側（history_file.rs）が預かって書き直す。
    pub fn take_ops(&mut self) -> Vec<HistoryOp> {
        std::mem::take(&mut self.ops)
    }

    /// ほかのデバイスの履歴を混ぜて替わった、読み直した履歴に入れ替える。まだ保存していない操作は当て直し、覚えたものは新しい方として後ろに残す。
    /// たどっている途中なら、出している履歴の位置がずれないよう、たどり終えてから入れ替える。
    pub fn reload(&mut self, mut entries: Vec<String>, pinned: Vec<String>) {
        self.set_pins(pinned);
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
        keep_pinned(fitted, String::as_str, &pins, self.size)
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

    /// 履歴をすべて消す。
    pub fn clear(&mut self) {
        self.entries.retain(|entry| self.pinned.contains(entry));
        self.ops.clear();
        self.reloaded = None;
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
        if index + 1 >= self.entries.len() {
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
                    body: "git log".into(),
                    index: 3,
                    pinned: false
                },
                HistoryItem {
                    body: "git status".into(),
                    index: 2,
                    pinned: false
                },
                HistoryItem {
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
    fn deleting_from_the_list_keeps_the_other_entry_being_shown() {
        let mut h = rec(&["A", "B", "A", "C"]);
        h.older("draft");
        assert_eq!(h.delete_text("A"), None);
        assert_eq!(h.older("C").as_deref(), Some("B"));
        // 出しているものを消すと、打っていた内容に戻る
        assert_eq!(h.delete_text("B").as_deref(), Some("draft"));
        assert!(!h.is_browsing());
        assert_eq!(h.entries(), strings(&["C"]));
    }

    #[test]
    fn pins_from_the_list_up_to_the_limit() {
        let mut h = rec(&["A", "B"]);
        h.resize(2);
        assert!(!h.toggle_pin_text("missing"));
        assert!(h.toggle_pin_text("A") && h.toggle_pin_text("B"));
        h.size = 1;
        assert!(h.toggle_pin_text("A"));
        assert!(!h.toggle_pin_text("A"));
    }

    #[test]
    fn resumes_browsing_with_the_draft_behind() {
        let mut h = rec(&["A", "B"]);
        assert!(!h.resume("gone", "draft"));
        assert!(h.resume("A", "draft"));
        assert_eq!(h.draft_behind(), Some("draft"));
        assert_eq!(h.newer().as_deref(), Some("B"));
        assert_eq!(h.newer().as_deref(), Some("draft"));
        assert_eq!(h.draft_behind(), None);
    }

    #[test]
    fn keeps_pins_and_sends_only_delete_when_removing() {
        let mut h = DraftHistory::new(3);
        h.reload(strings(&["P", "A", "B"]), vec![]);
        assert!(!h.toggle_pin());
        h.jump(0, "");
        assert!(h.toggle_pin());
        assert_eq!(h.take_ops(), vec![HistoryOp::Pin { text: "P".into() }]);
        h.record("C");
        assert_eq!(h.entries(), strings(&["P", "B", "C"]));
        h.take_ops();
        h.jump(0, "");
        h.delete();
        assert_eq!(h.take_ops(), vec![HistoryOp::Delete { text: "P".into() }]);
    }

    #[test]
    fn cannot_pin_when_pin_limit_is_full() {
        let mut h = DraftHistory::new(1);
        h.reload(strings(&["Q"]), vec![]);
        h.jump(0, "");
        h.reload(strings(&["P"]), strings(&["P"]));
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
        h.reload(strings(&["古い下書き", "新しい下書き"]), vec![]);
        assert_eq!(h.older("").as_deref(), Some("新しい下書き"));
        assert_eq!(h.older("").as_deref(), Some("古い下書き"));
    }

    #[test]
    fn retains_preload_records_after_loaded_entries() {
        let mut h = DraftHistory::default();
        h.record("読み込み前");
        h.reload(strings(&["保存済み"]), vec![]);
        assert_eq!(h.older("").as_deref(), Some("読み込み前"));
        assert_eq!(h.older("").as_deref(), Some("保存済み"));
    }

    #[test]
    fn limits_loaded_entries() {
        let mut h = DraftHistory::new(2);
        h.reload(strings(&["1", "2", "3"]), vec![]);
        assert_eq!(h.older("").as_deref(), Some("3"));
        assert_eq!(h.older("").as_deref(), Some("2"));
        assert_eq!(h.older(""), None);
    }

    #[test]
    fn zero_size_does_not_load_entries() {
        let mut h = DraftHistory::new(0);
        h.reload(strings(&["保存済み"]), vec![]);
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
        h.reload(strings(&["git status", "git log"]), vec![]);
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
        h.reload(strings(&["P"]), strings(&["P"]));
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
        h.reload(strings(&["git status", "git log"]), vec![]);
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
        h.reload(strings(&["git log", "git status", "git diff"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log", "git status", "git diff"]));
    }

    #[test]
    fn reload_keeps_unsaved_records() {
        let mut h = rec(&["git status"]);
        h.record("git push");
        h.reload(strings(&["git log", "git status"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log", "git status", "git push"]));
    }

    #[test]
    fn reload_does_not_duplicate_last_entry() {
        let mut h = rec(&["git status"]);
        h.record("git push");
        h.reload(strings(&["git status", "git push"]), vec![]);
        assert_eq!(h.entries(), strings(&["git status", "git push"]));
    }

    #[test]
    fn reload_respects_size_limit() {
        let mut h = DraftHistory::new(2);
        h.record("git push");
        h.reload(strings(&["git log", "git status"]), vec![]);
        assert_eq!(h.entries(), strings(&["git status", "git push"]));
    }

    #[test]
    fn reload_waits_until_browsing_ends() {
        let mut h = rec(&["git status", "git diff"]);
        assert_eq!(h.older("書きかけ").as_deref(), Some("git diff"));
        h.reload(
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
        h.reload(strings(&["git log", "git status"]), vec![]);
        assert_eq!(h.entries(), strings(&["git log", "git status"]));
    }

    #[test]
    fn recording_while_browsing_applies_reload_first() {
        let mut h = rec(&["git status"]);
        h.older("");
        h.reload(strings(&["git log", "git status"]), vec![]);
        h.record("git push");
        assert_eq!(h.entries(), strings(&["git log", "git status", "git push"]));
    }

    #[test]
    fn clear_before_reload_does_not_restore_unsaved_records() {
        let mut h = rec(&["git status"]);
        h.record("git push");
        h.clear();
        h.record("git pull");
        h.reload(vec![], vec![]);
        assert_eq!(h.entries(), strings(&["git pull"]));
    }

    #[test]
    fn clear_while_reload_waits_discards_reloaded_entries() {
        let mut h = rec(&["git status"]);
        h.older("");
        h.reload(strings(&["git log", "git status"]), vec![]);
        h.clear();
        assert!(h.entries().is_empty());
        assert!(!h.has_entries());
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
