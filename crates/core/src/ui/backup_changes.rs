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

fn label(value: &V, lang: Lang) -> Option<String> {
    let direct = match value {
        V::Language(_) => Msg::SettingsLanguage,
        V::Theme(_) => Msg::SettingsTheme,
        V::TextWindowAlwaysOnTop(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsDraftAlwaysOnTop,
                lang,
            ))
        }
        V::HideTextWindowOnBlur(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsHideDraftOnBlur,
                lang,
            ))
        }
        V::ShowTextWindowButtons(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsDraftButtons,
                lang,
            ))
        }
        V::TextWindowTransparent(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsDraftTransparent,
                lang,
            ))
        }
        V::TextWindowOpacity(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsDraftOpacity,
                lang,
            ))
        }
        V::TextWindowDisplay(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsDraftDisplay,
                lang,
            ))
        }
        V::ClearTextAfter(_) => {
            return Some(sub(
                Msg::SettingsSectionDraftWindow,
                Msg::SettingsClearTextAfter,
                lang,
            ))
        }
        V::TextHistorySize(_) => Msg::SettingsDraftHistorySize,
        V::TrimTrailingWhitespace(_) => Msg::SettingsTrimTrailing,
        V::PunctuationStyle(_) => {
            return Some(sub(
                Msg::SettingsCharWidth,
                Msg::SettingsCharWidthPunctuation,
                lang,
            ))
        }
        V::AlphabetWidth(_) => {
            return Some(sub(
                Msg::SettingsCharWidth,
                Msg::SettingsCharWidthAlphabet,
                lang,
            ))
        }
        V::DigitWidth(_) => {
            return Some(sub(
                Msg::SettingsCharWidth,
                Msg::SettingsCharWidthDigit,
                lang,
            ))
        }
        V::SpaceWidth(_) => {
            return Some(sub(
                Msg::SettingsCharWidth,
                Msg::SettingsCharWidthSpace,
                lang,
            ))
        }
        V::SymbolWidth(_) => {
            return Some(sub(
                Msg::SettingsCharWidth,
                Msg::SettingsCharWidthSymbol,
                lang,
            ))
        }
        V::KatakanaWidth(_) => {
            return Some(sub(
                Msg::SettingsCharWidth,
                Msg::SettingsCharWidthKatakana,
                lang,
            ))
        }
        V::ExcludeFromClipboardHistory(_) => Msg::SettingsExcludeHistory,
        V::TextFontSize(_) => Msg::SettingsDraftFontSize,
        V::TextColorLight(_) => {
            return Some(sub(
                Msg::SettingsDraftTextColor,
                Msg::SettingsDraftTextColorLight,
                lang,
            ))
        }
        V::TextColorDark(_) => {
            return Some(sub(
                Msg::SettingsDraftTextColor,
                Msg::SettingsDraftTextColorDark,
                lang,
            ))
        }
        V::InputGuidance(_) => Msg::SettingsDraftGuidance,
        V::Hotkey(_) => Msg::SettingsHotkey,
        V::TextWindowKeys(_) => Msg::SettingsCategoryKeys,
        V::TextFontFamily(_) => Msg::SettingsDraftFont,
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
    Some(direct.text(lang).into())
}

fn summarize(values: Vec<&V>, message: Msg, lang: Lang) -> Option<String> {
    let mut names: Vec<_> = values
        .into_iter()
        .filter_map(|value| label(value, lang))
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
pub fn restore_change_text(changes: &[BackupDifference], lang: Lang) -> RestoreChangeText {
    let rows_moved: Vec<_> = changes
        .iter()
        .filter_map(|change| match (&change.current, &change.restored) {
            (V::Deleted, V::Replacement(_)) | (V::Replacement(_), V::Deleted) => {
                Some("replacements")
            }
            (V::Deleted, V::Snippet(_)) | (V::Snippet(_), V::Deleted) => Some("snippets"),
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
        changes: summarize(changed, Msg::BackupRestoreChanges, lang),
        removes: summarize(removed, Msg::BackupRestoreRemoves, lang),
        brings_back: summarize(returned, Msg::BackupRestoreBringsBack, lang),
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
        BackupDifference {
            id: String::new(),
            current,
            restored,
        }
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
            restore_change_text(&changes, lang),
            RestoreChangeText {
                changes: Some(Msg::BackupRestoreChanges.fmt(lang, &[("names", &names)])),
                removes: None,
                brings_back: None
            }
        );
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
            restore_change_text(&changes, lang).changes,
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
            restore_change_text(&changes, lang),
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
            restore_change_text(&changes, lang),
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
                V::TextWindowTransparent(false),
                V::TextWindowTransparent(true),
                Msg::SettingsDraftTransparent,
            ),
            (
                V::TextWindowOpacity(80),
                V::TextWindowOpacity(50),
                Msg::SettingsDraftOpacity,
            ),
        ] {
            let names = sub(Msg::SettingsSectionDraftWindow, item, lang);
            assert_eq!(
                restore_change_text(&[diff(current, restored)], lang).changes,
                Some(Msg::BackupRestoreChanges.fmt(lang, &[("names", &names)]))
            );
        }
    }
}
