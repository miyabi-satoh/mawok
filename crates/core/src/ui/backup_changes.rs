//! バックアップから戻したときの変更を画面に出す文を作る。

use super::snippets::snippet_label;
use crate::{
    backup_restore::{BackupDifference, BackupValue as V},
    config::key,
    i18n::Lang,
    messages::Msg,
};

/// バックアップへ戻すと、変わる・消える・戻る項目の文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreChangeText {
    /// 変わる項目の文。
    pub changes: Option<String>,
    /// 消える項目の文。
    pub removes: Option<String>,
    /// 戻る項目の文。
    pub brings_back: Option<String>,
}

fn sub(group: Msg, item: Msg, lang: Lang) -> String {
    Msg::BackupLabelSub.fmt(
        lang,
        &[("group", &group.text(lang)), ("item", &item.text(lang))],
    )
}

fn label(value: &V, lang: Lang, on_phone: bool) -> Option<String> {
    let (group, item) = match value {
        V::ClearTextAfter(_) if on_phone => (None, Msg::PhoneClearTextAfter),
        V::TextFontSize(_) if on_phone => (None, Msg::PhoneFontSize),
        V::TextFontFamily(_) if on_phone => (None, Msg::PhoneFont),
        V::Language(_) => (None, Msg::SettingsLanguage),
        V::Theme(_) => (None, Msg::SettingsTheme),
        V::TextWindowAlwaysOnTop(_) => (
            Some(Msg::SettingsSectionDraftWindow),
            Msg::SettingsDraftAlwaysOnTop,
        ),
        V::HideTextWindowOnBlur(_) => (
            Some(Msg::SettingsSectionDraftWindow),
            Msg::SettingsHideDraftOnBlur,
        ),
        V::ShowTextWindowButtons(_) => (
            Some(Msg::SettingsSectionDraftWindow),
            Msg::SettingsDraftButtons,
        ),
        V::TextWindowOpacity(_) => (
            Some(Msg::SettingsSectionDraftWindow),
            Msg::SettingsDraftOpacity,
        ),
        V::TextWindowDisplay(_) => (
            Some(Msg::SettingsSectionDraftWindow),
            Msg::SettingsDraftDisplay,
        ),
        V::ClearTextAfter(_) => (
            Some(Msg::SettingsSectionDraftWindow),
            Msg::SettingsClearTextAfter,
        ),
        V::TextHistorySize(_) => (None, Msg::SettingsDraftHistorySize),
        V::TrimTrailingWhitespace(_) => (None, Msg::SettingsTrimTrailing),
        V::PunctuationStyle(_) => (
            Some(Msg::SettingsCharWidth),
            Msg::SettingsCharWidthPunctuation,
        ),
        V::AlphabetWidth(_) => (Some(Msg::SettingsCharWidth), Msg::SettingsCharWidthAlphabet),
        V::DigitWidth(_) => (Some(Msg::SettingsCharWidth), Msg::SettingsCharWidthDigit),
        V::SpaceWidth(_) => (Some(Msg::SettingsCharWidth), Msg::SettingsCharWidthSpace),
        V::SymbolWidth(_) => (Some(Msg::SettingsCharWidth), Msg::SettingsCharWidthSymbol),
        V::KatakanaWidth(_) => (Some(Msg::SettingsCharWidth), Msg::SettingsCharWidthKatakana),
        V::ExcludeFromClipboardHistory(_) => (None, Msg::SettingsExcludeHistory),
        V::KeepClipboardOnDevice(_) if on_phone => (None, Msg::PhoneKeepClipboard),
        // PC 版の画面にはない項目
        V::KeepClipboardOnDevice(_) => return None,
        V::TextFontSize(_) => (None, Msg::SettingsDraftFontSize),
        V::TextColorLight(_) => (
            Some(Msg::SettingsDraftTextColor),
            Msg::SettingsDraftTextColorLight,
        ),
        V::TextColorDark(_) => (
            Some(Msg::SettingsDraftTextColor),
            Msg::SettingsDraftTextColorDark,
        ),
        V::InputGuidance(_) => (None, Msg::SettingsDraftGuidance),
        V::Hotkey(_) => (None, Msg::SettingsHotkey),
        V::TextWindowKeys(_) => (None, Msg::SettingsCategoryKeys),
        V::TextFontFamily(_) => (None, Msg::SettingsDraftFont),
        V::Replacement(row) => {
            let name = if row.from.is_empty() {
                Msg::SettingsRowEmpty.text(lang)
            } else {
                &row.from
            };
            return Some(Msg::BackupRowReplacement.fmt(lang, &[("name", &name)]));
        }
        V::Snippet(row) => {
            let name = snippet_label(row);
            let name = if name.is_empty() {
                Msg::SettingsRowEmpty.text(lang)
            } else {
                name
            };
            return Some(Msg::BackupRowSnippet.fmt(lang, &[("name", &name)]));
        }
        V::Order(name) => {
            let name = match name.as_str() {
                key::REPLACEMENTS => Msg::SettingsReplacements.text(lang),
                key::SNIPPETS => Msg::SettingsCategorySnippets.text(lang),
                _ => name,
            };
            return Some(Msg::BackupOrder.fmt(lang, &[("name", &name)]));
        }
        V::Deleted => return None,
    };
    Some(match group {
        Some(group) => sub(group, item, lang),
        None => item.text(lang).into(),
    })
}

fn summarize(values: Vec<&V>, message: Msg, lang: Lang, on_phone: bool) -> Option<String> {
    let mut names: Vec<_> = values
        .into_iter()
        .filter_map(|value| label(value, lang, on_phone))
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        return None;
    }
    if names.len() > 3 {
        let extra = names.len() - 3;
        names.truncate(3);
        names.push(Msg::BackupRestoreMore.fmt(lang, &[("count", &extra)]));
    }
    let names = names.join(if lang == Lang::Ja { "、" } else { ", " });
    Some(message.fmt(lang, &[("names", &names)]))
}

/// バックアップへ戻すと、変わる・消える・戻る項目。行が消える・戻るときは、同じことを2回言わないよう、その一覧の並びは挙げない。
/// `on_phone` なら、スマホ版の画面で使う項目の名前にする。
pub fn restore_change_text(
    changes: &[BackupDifference],
    lang: Lang,
    on_phone: bool,
) -> RestoreChangeText {
    let rows_moved: Vec<_> = changes
        .iter()
        .filter_map(|change| match (&change.current, &change.restored) {
            (V::Deleted, V::Replacement(_)) | (V::Replacement(_), V::Deleted) => {
                Some(key::REPLACEMENTS)
            }
            (V::Deleted, V::Snippet(_)) | (V::Snippet(_), V::Deleted) => Some(key::SNIPPETS),
            _ => None,
        })
        .collect();
    let mut changed = Vec::new();
    let mut removed = Vec::new();
    let mut returned = Vec::new();
    for change in changes {
        match (&change.current, &change.restored) {
            (V::Deleted, V::Deleted) => {}
            (V::Deleted, value) => returned.push(value),
            (value, V::Deleted) => removed.push(value),
            (_, V::Order(name)) if rows_moved.contains(&name.as_str()) => {}
            (_, value) => changed.push(value),
        }
    }
    RestoreChangeText {
        changes: summarize(changed, Msg::BackupRestoreChanges, lang, on_phone),
        removes: summarize(removed, Msg::BackupRestoreRemoves, lang, on_phone),
        brings_back: summarize(returned, Msg::BackupRestoreBringsBack, lang, on_phone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Snippet, Theme},
        text::Replacement,
    };
    fn diff(current: V, restored: V) -> BackupDifference {
        BackupDifference { current, restored }
    }

    fn replacement() -> Replacement {
        Replacement {
            from: "濃度".into(),
            to: "Node.js".into(),
            enabled: true,
        }
    }

    fn snippet() -> Snippet {
        Snippet {
            name: "挨拶".into(),
            body: "お世話になっております。\n佐藤です。".into(),
            enabled: true,
        }
    }

    fn row_names(lang: Lang) -> String {
        let a = Msg::BackupRowReplacement.fmt(lang, &[("name", &"濃度")]);
        let b = Msg::BackupRowSnippet.fmt(lang, &[("name", &"挨拶")]);
        format!("{a}, {b}")
    }

    #[test]
    fn shows_first_three_changes_and_remaining_count() {
        let mut repl = replacement();
        repl.to = "戻した値".into();
        let mut snip = snippet();
        snip.body = "戻した本文".into();
        let changes = vec![
            diff(V::Theme(Theme::Dark), V::Theme(Theme::Light)),
            diff(V::Replacement(replacement()), V::Replacement(repl)),
            diff(
                V::Order("replacements".into()),
                V::Order("replacements".into()),
            ),
            diff(V::Snippet(snippet()), V::Snippet(snip)),
        ];
        let lang = Lang::Ja;
        let names = [
            Msg::SettingsTheme.text(lang).to_string(),
            Msg::BackupRowReplacement.fmt(lang, &[("name", &"濃度")]),
            Msg::BackupOrder.fmt(lang, &[("name", &Msg::SettingsReplacements.text(lang))]),
            Msg::BackupRestoreMore.fmt(lang, &[("count", &1)]),
        ]
        .join("、");
        assert_eq!(
            restore_change_text(&changes, lang, false),
            RestoreChangeText {
                changes: Some(Msg::BackupRestoreChanges.fmt(lang, &[("names", &names)])),
                removes: None,
                brings_back: None
            }
        );
    }

    #[test]
    fn names_the_phone_only_setting_only_on_the_phone() {
        let changes = [diff(
            V::KeepClipboardOnDevice(true),
            V::KeepClipboardOnDevice(false),
        )];
        let text = |on_phone| restore_change_text(&changes, Lang::Ja, on_phone).changes;
        assert_eq!(text(false), None);
        assert!(text(true).is_some());
    }

    #[test]
    fn omits_order_for_lists_with_removed_or_restored_rows() {
        let changes = vec![
            diff(V::Snippet(snippet()), V::Deleted),
            diff(V::Order("snippets".into()), V::Order("snippets".into())),
            diff(
                V::Order("replacements".into()),
                V::Order("replacements".into()),
            ),
        ];
        let lang = Lang::Ja;
        let order = Msg::BackupOrder.fmt(lang, &[("name", &Msg::SettingsReplacements.text(lang))]);
        assert_eq!(
            restore_change_text(&changes, lang, false).changes,
            Some(Msg::BackupRestoreChanges.fmt(lang, &[("names", &order)]))
        );
    }

    #[test]
    fn names_removed_rows_from_current_values() {
        let changes = vec![
            diff(V::Replacement(replacement()), V::Deleted),
            diff(V::Snippet(snippet()), V::Deleted),
        ];
        let lang = Lang::En;
        assert_eq!(
            restore_change_text(&changes, lang, false),
            RestoreChangeText {
                changes: None,
                removes: Some(Msg::BackupRestoreRemoves.fmt(lang, &[("names", &row_names(lang))])),
                brings_back: None
            }
        );
    }

    #[test]
    fn names_restored_rows_from_restored_values() {
        let changes = vec![
            diff(V::Deleted, V::Replacement(replacement())),
            diff(V::Deleted, V::Snippet(snippet())),
        ];
        let lang = Lang::En;
        assert_eq!(
            restore_change_text(&changes, lang, false),
            RestoreChangeText {
                changes: None,
                removes: None,
                brings_back: Some(
                    Msg::BackupRestoreBringsBack.fmt(lang, &[("names", &row_names(lang))])
                )
            }
        );
    }

    #[test]
    fn prefixes_text_window_settings_with_group() {
        let lang = Lang::Ja;
        for (current, restored, item) in [
            (
                V::TextWindowAlwaysOnTop(true),
                V::TextWindowAlwaysOnTop(false),
                Msg::SettingsDraftAlwaysOnTop,
            ),
            (
                V::HideTextWindowOnBlur(true),
                V::HideTextWindowOnBlur(false),
                Msg::SettingsHideDraftOnBlur,
            ),
            (
                V::ShowTextWindowButtons(true),
                V::ShowTextWindowButtons(false),
                Msg::SettingsDraftButtons,
            ),
            (
                V::TextWindowOpacity(80),
                V::TextWindowOpacity(50),
                Msg::SettingsDraftOpacity,
            ),
        ] {
            let names = sub(Msg::SettingsSectionDraftWindow, item, lang);
            assert_eq!(
                restore_change_text(&[diff(current, restored)], lang, false).changes,
                Some(Msg::BackupRestoreChanges.fmt(lang, &[("names", &names)]))
            );
        }
    }
}
