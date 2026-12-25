//! 失敗の符号を画面に出す文にする。

use crate::{error_codes as codes, i18n::Lang, messages::Msg};

/// 設定画面の「設定の保存先」に出す、設定の保存先の問題（ConfigProblem）
#[derive(Clone)]
pub enum SettingsProblem {
    /// 読めなかった設定のファイルの名前
    Unreadable { files: Vec<String> },
    /// 今は読み出せない設定のファイルの名前（クラウドストレージがまだ落としていない など）。読めるようになると読み直す
    NotRead { files: Vec<String> },
    /// 見つからない、選んだ置き場のフォルダーか symlink の先。置き場そのものを指すパスは、`settings_problem_notice` に
    /// 渡す settings_dir と同じ書き方にする（パスを繰り返さずに出すため）
    FolderMissing { path: String },
    /// 読む許可が要る、設定のファイルの symlink の先（macOS のサンドボックス）。画面は許可を求めるボタンを出す
    AccessNeeded { path: String },
}

/// 置き場の都合で保存しなかった失敗の、設定を保存したときの文と、設定の保存先を替えたときの文。ほかの失敗なら None。
fn storage_problem(code: &str) -> Option<(Msg, Msg)> {
    Some(match code {
        codes::SETTINGS_FILE_UNREADABLE => {
            (Msg::SettingsFileUnreadable, Msg::SettingsFolderUnreadable)
        }
        codes::SETTINGS_FILE_NOT_READ => (Msg::SettingsFileNotRead, Msg::SettingsFolderNotRead),
        codes::SETTINGS_FOLDER_UNAVAILABLE => (
            Msg::SettingsFolderUnavailable,
            Msg::SettingsFolderLinkMissing,
        ),
        codes::SETTINGS_ACCESS_DENIED => {
            (Msg::SettingsAccessDenied, Msg::SettingsFolderAccessDenied)
        }
        _ => return None,
    })
}

/// 理由を判別できない失敗の文。起きたことだけを出し、原文はログに残す。
fn unknown_failure(code: &str) -> Msg {
    log::error!("{code}");
    Msg::SettingsFailed
}

/// 設定の保存を、置き場の都合で保存しなかったときの文。ほかの失敗なら None。
/// 読めない設定のファイルは手で書きかけのものを消さないよう書き換えない。選んだフォルダーが無い間も、つながった後のファイルを既定の設定で上書きしない。
pub fn settings_save_problem(code: &str, lang: Lang) -> Option<&'static str> {
    storage_problem(code).map(|(saving, _)| saving.text(lang))
}

/// 設定を保存できなかったときの文。置き場の都合なら理由の文、ほかは失敗した事実の文にする。
pub fn settings_failure(code: &str, lang: Lang) -> String {
    storage_problem(code)
        .map_or_else(|| unknown_failure(code), |(saving, _)| saving)
        .text(lang)
        .into()
}

/// 設定の保存先を替えられなかったときの文。置き場の都合でなければ、失敗した事実の文にする。
pub fn settings_folder_problem(code: &str, lang: Lang) -> String {
    storage_problem(code)
        .map_or_else(|| unknown_failure(code), |(_, moving)| moving)
        .text(lang)
        .into()
}

/// 「設定の保存先」に出す、設定の保存先の今の問題の知らせ。見つからないのが行に出している保存先そのものなら、パスを繰り返さない。symlink の先が無いときだけ、そのパスを出す。
pub fn settings_problem_notice(
    problem: &SettingsProblem,
    settings_dir: &str,
    lang: Lang,
) -> String {
    match problem {
        SettingsProblem::Unreadable { files } => {
            Msg::SettingsFileUnreadableNotice.fmt(lang, &[("files", &files.join(", "))])
        }
        SettingsProblem::NotRead { files } => {
            Msg::SettingsFileNotReadNotice.fmt(lang, &[("files", &files.join(", "))])
        }
        SettingsProblem::FolderMissing { path } if path == settings_dir => {
            Msg::SettingsFolderDirMissing.text(lang).into()
        }
        SettingsProblem::FolderMissing { path } => {
            Msg::SettingsFolderMissing.fmt(lang, &[("path", path)])
        }
        SettingsProblem::AccessNeeded { path } => {
            Msg::SettingsFolderAccessNeeded.fmt(lang, &[("path", path)])
        }
    }
}

/// テキストウィンドウでファイルを開けなかったときの文。UTF-8 のテキストでなければその旨、ほかはログに記録する。
pub fn draft_file_problem(code: &str, lang: Lang) -> String {
    if code == codes::FILE_NOT_UTF8 {
        Msg::DraftFileNotUtf8.text(lang).into()
    } else {
        log::error!("{code}");
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestLogger;
    static LOGGER: TestLogger = TestLogger;
    static LOGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    static LOGGER_INIT: std::sync::Once = std::sync::Once::new();
    impl log::Log for TestLogger {
        fn enabled(&self, _: &log::Metadata<'_>) -> bool {
            true
        }
        fn log(&self, record: &log::Record<'_>) {
            LOGS.lock().unwrap().push(record.args().to_string());
        }
        fn flush(&self) {}
    }

    fn capture_logs() {
        LOGGER_INIT.call_once(|| {
            log::set_logger(&LOGGER).unwrap();
            log::set_max_level(log::LevelFilter::Error);
        });
    }

    fn logged(text: &str) -> bool {
        LOGS.lock()
            .unwrap()
            .iter()
            .any(|message| message.contains(text))
    }

    #[test]
    fn reports_unreadable_file_code_only() {
        assert_eq!(
            settings_save_problem(codes::SETTINGS_FILE_UNREADABLE, Lang::En),
            Some(Msg::SettingsFileUnreadable.text(Lang::En))
        );
        assert_eq!(settings_save_problem(codes::KEYS_INVALID, Lang::En), None);
    }

    #[test]
    fn settings_failure_reports_storage_reason() {
        assert_eq!(
            settings_failure(codes::SETTINGS_FOLDER_UNAVAILABLE, Lang::En),
            Msg::SettingsFolderUnavailable.text(Lang::En)
        );
    }

    #[test]
    fn settings_failure_reports_fact_for_other_error() {
        capture_logs();
        assert_eq!(
            settings_failure("Error: disk full", Lang::En),
            Msg::SettingsFailed.text(Lang::En)
        );
        assert!(logged("disk full"));
    }

    #[test]
    fn folder_problem_reports_each_storage_reason() {
        for (code, msg) in [
            (
                codes::SETTINGS_FILE_UNREADABLE,
                Msg::SettingsFolderUnreadable,
            ),
            (
                codes::SETTINGS_FOLDER_UNAVAILABLE,
                Msg::SettingsFolderLinkMissing,
            ),
            (
                codes::SETTINGS_ACCESS_DENIED,
                Msg::SettingsFolderAccessDenied,
            ),
        ] {
            assert_eq!(settings_folder_problem(code, Lang::En), msg.text(Lang::En));
        }
    }

    #[test]
    fn folder_problem_reports_fact_for_other_error() {
        capture_logs();
        assert_eq!(
            settings_folder_problem("disk full", Lang::En),
            Msg::SettingsFailed.text(Lang::En)
        );
        assert!(logged("disk full"));
    }

    #[test]
    fn notice_lists_unreadable_files() {
        let p = SettingsProblem::Unreadable {
            files: vec!["settings.toml".into(), "snippets.toml".into()],
        };
        assert_eq!(
            settings_problem_notice(&p, "/a/Mawok", Lang::En),
            Msg::SettingsFileUnreadableNotice
                .fmt(Lang::En, &[("files", &"settings.toml, snippets.toml")])
        );
    }

    #[test]
    fn notice_does_not_repeat_missing_settings_folder() {
        let p = SettingsProblem::FolderMissing {
            path: "/a/Mawok".into(),
        };
        assert_eq!(
            settings_problem_notice(&p, "/a/Mawok", Lang::En),
            Msg::SettingsFolderDirMissing.text(Lang::En)
        );
    }

    #[test]
    fn notice_shows_missing_symlink_target() {
        let p = SettingsProblem::FolderMissing {
            path: "/a/dotfiles/settings.toml".into(),
        };
        assert_eq!(
            settings_problem_notice(&p, "/a/Mawok", Lang::En),
            Msg::SettingsFolderMissing.fmt(Lang::En, &[("path", &"/a/dotfiles/settings.toml")])
        );
    }

    #[test]
    fn notice_shows_path_requiring_access() {
        let p = SettingsProblem::AccessNeeded {
            path: "/a/settings.toml".into(),
        };
        assert_eq!(
            settings_problem_notice(&p, "/a/Mawok", Lang::En),
            Msg::SettingsFolderAccessNeeded.fmt(Lang::En, &[("path", &"/a/settings.toml")])
        );
    }

    #[test]
    fn reports_non_utf8_file() {
        assert_eq!(
            draft_file_problem(codes::FILE_NOT_UTF8, Lang::En),
            Msg::DraftFileNotUtf8.text(Lang::En)
        );
    }

    #[test]
    fn hides_other_file_errors() {
        capture_logs();
        assert_eq!(draft_file_problem("Error: permission denied", Lang::En), "");
        assert!(logged("permission denied"));
    }
}
