//! OS のトレイを作る前に、メニューの項目と文言を決める。
use mawok_core::{draft_keys::Platform, i18n::Lang, ui::keys::format_keys};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    SettingsUnreadable,
    Settings,
    Hotkey,
    Autostart,
}

impl Problem {
    pub fn id(self) -> &'static str {
        match self {
            Self::SettingsUnreadable => "problem-settings-unreadable",
            Self::Settings => "problem-settings",
            Self::Hotkey => "problem-hotkey",
            Self::Autostart => "problem-autostart",
        }
    }

    fn text(self, lang: Lang) -> &'static str {
        match self {
            Self::SettingsUnreadable => lang.settings_file_problem(),
            Self::Settings => lang.settings_problem(),
            Self::Hotkey => lang.hotkey_problem(),
            Self::Autostart => lang.autostart_problem(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: &'static str,
    pub label: String,
    /// メニューに出すホットキー
    pub accelerator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item(Item),
    Separator,
}

/// トレイに出すホットキー。登録できていないか、外していれば None
pub fn shown_hotkey<'a>(hotkey: &'a str, problems: &[Problem]) -> Option<&'a str> {
    (!problems.contains(&Problem::Hotkey) && !hotkey.is_empty()).then_some(hotkey)
}

pub fn menu(lang: Lang, platform: Platform, hotkey: &str, problems: &[Problem]) -> Vec<Entry> {
    let item = |id, label: String, accelerator| {
        Entry::Item(Item {
            id,
            label,
            accelerator,
        })
    };
    let mut entries: Vec<_> = problems
        .iter()
        .map(|problem| item(problem.id(), format!("⚠ {}", problem.text(lang)), None))
        .collect();
    if !entries.is_empty() {
        entries.push(Entry::Separator);
    }
    let accelerator = shown_hotkey(hotkey, problems).map(|hotkey| format_keys(hotkey, platform));
    entries.extend([
        item("show", lang.toggle_draft().into(), accelerator),
        item("settings", lang.settings().into(), None),
        item("manual", lang.manual().into(), None),
        Entry::Separator,
        item("quit", lang.quit().into(), None),
    ]);
    entries
}

pub fn tooltip(problems: &[Problem]) -> &'static str {
    if problems.is_empty() {
        "Mawok"
    } else {
        "Mawok ⚠"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 言語とホットキーの失敗をメニューに反映する() {
        let ok = menu(
            Lang::Ja,
            Platform::Windows,
            "CommandOrControl+Shift+Space",
            &[],
        );
        let Entry::Item(show) = &ok[0] else { panic!() };
        assert_eq!(show.label, "テキストウィンドウを表示／非表示");
        assert_eq!(show.accelerator.as_deref(), Some("Ctrl+Shift+Space"));
        let failed = menu(
            Lang::En,
            Platform::Windows,
            "CommandOrControl+Shift+Space",
            &[Problem::Hotkey],
        );
        let Entry::Item(problem) = &failed[0] else {
            panic!()
        };
        assert_eq!(problem.label, "⚠ Couldn't Register the Hotkey");
        let Entry::Item(show) = &failed[2] else {
            panic!()
        };
        assert_eq!(show.label, "Show/Hide Text Window");
        assert_eq!(show.accelerator, None);
        assert_eq!(tooltip(&[Problem::Hotkey]), "Mawok ⚠");
    }

    #[test]
    fn 設定と自動起動の問題を両言語で知らせる() {
        for (lang, settings, autostart) in [
            (
                Lang::Ja,
                "⚠ 設定を保存できません",
                "⚠ ログイン時の起動を設定できません",
            ),
            (
                Lang::En,
                "⚠ Settings Can't Be Saved",
                "⚠ Couldn't Set Up Launch at Login",
            ),
        ] {
            let entries = menu(
                lang,
                Platform::Linux,
                "",
                &[Problem::Settings, Problem::Autostart],
            );
            let Entry::Item(first) = &entries[0] else {
                panic!()
            };
            let Entry::Item(second) = &entries[1] else {
                panic!()
            };
            assert_eq!(first.label, settings);
            assert_eq!(second.label, autostart);
            assert_eq!(tooltip(&[Problem::Settings]), "Mawok ⚠");
        }
    }
}
