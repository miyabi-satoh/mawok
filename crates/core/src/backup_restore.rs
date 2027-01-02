//! バックアップから戻すときの設定と、戻すと今から変わる所（docs/config.md「バックアップ」）

use std::collections::BTreeSet;

use crate::{
    config::{key, ClearTextAfter, Config, Language, Snippet, TextWindowDisplay, Theme},
    draft_keys::DraftKeys,
    text::{KatakanaWidth, PunctuationStyle, Replacement, WidthStyle},
};

/// 戻すと変わる1項目の値。種類は設定の項目名と、行の種類。戻す画面が、設定の画面と同じ言い方で出す
#[derive(Debug, Clone, PartialEq)]
pub enum BackupValue {
    Language(Language),
    Theme(Theme),
    TextWindowAlwaysOnTop(bool),
    HideTextWindowOnBlur(bool),
    ShowTextWindowButtons(bool),
    TextWindowOpacity(u8),
    TextWindowDisplay(TextWindowDisplay),
    ClearTextAfter(ClearTextAfter),
    TextHistorySize(u16),
    TrimTrailingWhitespace(bool),
    PunctuationStyle(PunctuationStyle),
    AlphabetWidth(WidthStyle),
    DigitWidth(WidthStyle),
    SpaceWidth(WidthStyle),
    SymbolWidth(WidthStyle),
    KatakanaWidth(KatakanaWidth),
    ExcludeFromClipboardHistory(bool),
    KeepClipboardOnDevice(bool),
    TextFontSize(u16),
    TextColorLight(String),
    TextColorDark(String),
    InputGuidance(Option<String>),
    Hotkey(String),
    TextWindowKeys(Box<DraftKeys>),
    TextFontFamily(String),
    Replacement(Replacement),
    Snippet(Snippet),
    /// 行の並び。値は一覧の項目名（`replacements`・`snippets`）
    Order(String),
    /// 行が無い（消える・戻る）
    Deleted,
}

/// 戻すと変わる1項目
#[derive(Debug, Clone, PartialEq)]
pub struct BackupDifference {
    pub current: BackupValue,
    pub restored: BackupValue,
}

impl BackupValue {
    fn is_used(&self, on_phone: bool) -> bool {
        if !on_phone {
            return !matches!(self, Self::KeepClipboardOnDevice(_));
        }
        !matches!(
            self,
            Self::TextWindowAlwaysOnTop(_)
                | Self::HideTextWindowOnBlur(_)
                | Self::ShowTextWindowButtons(_)
                | Self::TextWindowOpacity(_)
                | Self::TextWindowDisplay(_)
                | Self::ExcludeFromClipboardHistory(_)
                | Self::Hotkey(_)
                | Self::TextWindowKeys(_)
        )
    }
}

/// 戻す画面に並べるバックアップ。名前は UTC の作成日時で、画面は今との違いを選ぶ手がかりとして出す
#[derive(Debug, Clone, PartialEq)]
pub struct Backup {
    pub name: String,
    /// 作った時刻（UNIX 時刻のミリ秒）。名前から読めなければ None
    pub created_at: Option<u64>,
    pub changes: Vec<BackupDifference>,
}

/// バックアップへ戻した後の設定。デバイスごとに決める項目（ログイン時の起動）は今のまま残す。履歴の件数も、減るときは
/// 今のまま残す。履歴はバックアップに入っていないので、減らして消えた履歴は、戻す前のバックアップからも戻せない。
/// `loaded` は、今の設定が保存先から読んだものか。読めていなければ今の件数は既定の値なので、バックアップの件数にする
pub fn restore(current: &Config, loaded: bool, backup: &Config) -> Config {
    let size = backup.text_history_size;
    Config {
        autostart: current.autostart,
        text_history_size: if loaded {
            size.max(current.text_history_size)
        } else {
            size
        },
        ..backup.clone()
    }
}

/// 今の設定と戻した後の設定の違い。行は、置き換え辞書は置き換える前の文字列、定型文は見出しと本文で見分ける。
/// 行に ID を持たないので、中身の主な所が同じ行を同じ行とみる。
/// スマホ版（`on_phone`）か PC 版だけの項目は、もう一方の画面に無いので挙げない
pub fn differences(current: &Config, restored: &Config, on_phone: bool) -> Vec<BackupDifference> {
    let mut differences: Vec<_> = settings(current)
        .into_iter()
        .zip(settings(restored))
        .filter(|(now, then)| now != then && now.is_used(on_phone))
        .map(|(current, restored)| BackupDifference { current, restored })
        .collect();
    differences.extend(row_differences(
        key::REPLACEMENTS,
        &current.replacements,
        &restored.replacements,
        |row| row.from.clone(),
        BackupValue::Replacement,
    ));
    differences.extend(row_differences(
        key::SNIPPETS,
        &current.snippets,
        &restored.snippets,
        |row| format!("{}\n{}", row.name, row.body),
        BackupValue::Snippet,
    ));
    differences
}

fn settings(config: &Config) -> Vec<BackupValue> {
    use BackupValue as V;
    vec![
        V::Language(config.language),
        V::Theme(config.theme),
        V::TextWindowAlwaysOnTop(config.text_window_always_on_top),
        V::HideTextWindowOnBlur(config.hide_text_window_on_blur),
        V::ShowTextWindowButtons(config.show_text_window_buttons),
        V::TextWindowOpacity(config.text_window_opacity),
        V::TextWindowDisplay(config.text_window_display),
        V::ClearTextAfter(config.clear_text_after),
        V::TextHistorySize(config.text_history_size),
        V::TrimTrailingWhitespace(config.trim_trailing_whitespace),
        V::PunctuationStyle(config.punctuation_style),
        V::AlphabetWidth(config.char_widths.alphabet),
        V::DigitWidth(config.char_widths.digit),
        V::SpaceWidth(config.char_widths.space),
        V::SymbolWidth(config.char_widths.symbol),
        V::KatakanaWidth(config.char_widths.katakana),
        V::ExcludeFromClipboardHistory(config.exclude_from_clipboard_history),
        V::KeepClipboardOnDevice(config.keep_clipboard_on_device),
        V::TextFontSize(config.text_font_size),
        V::TextColorLight(config.text_color_light.clone()),
        V::TextColorDark(config.text_color_dark.clone()),
        V::InputGuidance(config.input_guidance.clone()),
        V::Hotkey(config.hotkey.clone()),
        V::TextWindowKeys(Box::new(config.text_window_keys.clone())),
        V::TextFontFamily(config.text_font_family.clone()),
    ]
}

fn row_differences<T: Clone + PartialEq>(
    list: &str,
    current: &[T],
    restored: &[T],
    identity: impl Fn(&T) -> String,
    wrap: fn(T) -> BackupValue,
) -> Vec<BackupDifference> {
    let ids: BTreeSet<String> = current.iter().chain(restored).map(&identity).collect();
    let mut differences = Vec::new();
    for id in ids {
        let now: Vec<_> = current.iter().filter(|row| identity(row) == id).collect();
        let then: Vec<_> = restored.iter().filter(|row| identity(row) == id).collect();
        for index in 0..now.len().max(then.len()) {
            let (a, b) = (now.get(index).copied(), then.get(index).copied());
            if a != b {
                differences.push(BackupDifference {
                    current: a.cloned().map_or(BackupValue::Deleted, wrap),
                    restored: b.cloned().map_or(BackupValue::Deleted, wrap),
                });
            }
        }
    }
    let order = |rows: &[T]| rows.iter().map(&identity).collect::<Vec<_>>();
    if order(current) != order(restored) {
        differences.push(BackupDifference {
            current: BackupValue::Order(list.to_string()),
            restored: BackupValue::Order(list.to_string()),
        });
    }
    differences
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::replacement;

    #[test]
    fn detects_changes_to_the_second_replacement_with_the_same_from() {
        let current = vec![replacement("a", "first"), replacement("a", "old")];
        let restored = vec![replacement("a", "first"), replacement("a", "new")];
        let differences = row_differences(
            "replacements",
            &current,
            &restored,
            |row| row.from.clone(),
            BackupValue::Replacement,
        );
        assert_eq!(differences.len(), 1);
    }

    #[test]
    fn keeps_autostart_and_lists_what_changes() {
        let current = Config {
            autostart: false,
            theme: Theme::Dark,
            replacements: vec![replacement("濃度", "Node.js"), replacement("a", "b")],
            ..Config::default()
        };
        let backup = Config {
            replacements: vec![replacement("a", "c"), replacement("くろーど", "Claude")],
            ..Config::default()
        };
        let restored = restore(&current, true, &backup);
        assert!(!restored.autostart);
        let changes = differences(&current, &restored, false);
        let row = |from, to| BackupValue::Replacement(replacement(from, to));
        let order = || BackupValue::Order(key::REPLACEMENTS.to_string());
        let change = |current, restored| BackupDifference { current, restored };
        assert_eq!(
            changes,
            [
                change(
                    BackupValue::Theme(Theme::Dark),
                    BackupValue::Theme(Theme::System)
                ),
                change(row("a", "b"), row("a", "c")),
                change(BackupValue::Deleted, row("くろーど", "Claude")),
                change(row("濃度", "Node.js"), BackupValue::Deleted),
                change(order(), order()),
            ]
        );
    }

    #[test]
    fn lists_only_the_items_on_the_screen() {
        let changed = Config {
            keep_clipboard_on_device: true,
            text_window_always_on_top: !Config::default().text_window_always_on_top,
            ..Config::default()
        };
        let names = |on_phone| {
            differences(&Config::default(), &changed, on_phone)
                .into_iter()
                .map(|difference| difference.restored)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(true), [BackupValue::KeepClipboardOnDevice(true)]);
        assert_eq!(
            names(false),
            [BackupValue::TextWindowAlwaysOnTop(
                changed.text_window_always_on_top
            )]
        );
    }

    /// 件数を減らして消えた履歴は戻せないので、減るときは今の件数のままにする
    #[test]
    fn does_not_reduce_the_history_size() {
        let with = |text_history_size| Config {
            text_history_size,
            ..Config::default()
        };
        for (current, backup, expected) in [(100, 0, 100), (100, 20, 100), (20, 100, 100)] {
            let restored = restore(&with(current), true, &with(backup));
            assert_eq!(restored.text_history_size, expected, "{current} {backup}");
        }
        assert!(differences(&with(100), &restore(&with(100), true, &with(20)), false).is_empty());
        // 今の設定を読めていなければ、今の件数は利用者が選んだ値ではない
        assert_eq!(restore(&with(100), false, &with(0)).text_history_size, 0);
    }

    #[test]
    fn nothing_differs_from_the_same_settings() {
        let config = Config {
            replacements: vec![replacement("a", "b")],
            ..Config::default()
        };
        assert!(differences(&config, &restore(&config, true, &config), false).is_empty());
    }
}
