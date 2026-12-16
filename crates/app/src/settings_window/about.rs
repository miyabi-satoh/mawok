//! 設定の「このアプリについて」。アプリの名前・版・規約のリンク・使い方・ログ・バックアップ（backup-dialog.svelte）・第三者のソフトウェア
use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    backup_restore::Backup,
    error_codes,
    i18n::Lang,
    messages::Msg,
    ui::{backup_changes::restore_change_text, errors::settings_failure},
};

use super::{SettingsView, actions, description, lang, outline_button, row, section, text};

const TERMS_URL: &str = "https://amiiby.com/apps/mawok/terms/";
const PRIVACY_URL: &str = "https://amiiby.com/apps/mawok/privacy/";
const CONTACT_URL: &str = "https://amiiby.com/about/";

/// バックアップを作った日時。手元の時刻で、言語の書き方にする（Intl.DateTimeFormat の ja-JP・en-US の numeric と同じ形）
pub(crate) fn backup_date(backup: &Backup, lang: Lang) -> String {
    use chrono::{Datelike as _, TimeZone as _, Timelike as _};
    let Some(at) = backup
        .created_at
        .and_then(|ms| chrono::Local.timestamp_millis_opt(ms as i64).single())
    else {
        return backup.name.clone();
    };
    match lang {
        Lang::Ja => format!(
            "{}/{}/{} {}:{:02}:{:02}",
            at.year(),
            at.month(),
            at.day(),
            at.hour(),
            at.minute(),
            at.second()
        ),
        Lang::En => {
            let (pm, hour) = at.hour12();
            format!(
                "{}/{}/{}, {}:{:02}:{:02}\u{202f}{}",
                at.month(),
                at.day(),
                at.year(),
                hour,
                at.minute(),
                at.second(),
                if pm { "PM" } else { "AM" }
            )
        }
    }
}

/// 「バックアップから戻す」の窓の中身。窓は開いたまま、戻した後に一覧を読み直す
#[derive(Default)]
pub(crate) struct BackupDialog {
    pub backups: Vec<Backup>,
    pub selected: Option<String>,
    pub notice: Option<String>,
}

impl BackupDialog {
    fn load(&mut self, message: Option<String>, cx: &App) {
        self.selected = None;
        self.notice = message;
        match actions::backups(cx) {
            Ok(backups) => self.backups = backups,
            Err(error) => {
                log::warn!("couldn't list settings backups: {error}");
                self.backups = Vec::new();
                self.notice = Some(settings_failure(&error, crate::settings::lang(cx)));
            }
        }
    }
}

/// 「このアプリについて」の頭に出すアプリのアイコン（Tauri 版の static/icon.png と同じ図柄）
fn app_icon() -> std::sync::Arc<Image> {
    static ICON: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        std::sync::Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../../../src-tauri/icons/128x128@2x.png").to_vec(),
        ))
    })
    .clone()
}

fn app_name(lang: Lang) -> &'static str {
    if cfg!(target_os = "macos") {
        Msg::SettingsAppNameMacos.text(lang)
    } else if cfg!(windows) {
        Msg::SettingsAppNameWindows.text(lang)
    } else {
        Msg::SettingsAppNameLinux.text(lang)
    }
}

fn reveal_log_labels(lang: Lang) -> (&'static str, &'static str) {
    if cfg!(target_os = "macos") {
        (
            Msg::SettingsRevealMacos.text(lang),
            Msg::SettingsRevealLogMacos.text(lang),
        )
    } else if cfg!(windows) {
        (
            Msg::SettingsRevealWindows.text(lang),
            Msg::SettingsRevealLogWindows.text(lang),
        )
    } else {
        (
            Msg::SettingsRevealLinux.text(lang),
            Msg::SettingsRevealLogLinux.text(lang),
        )
    }
}

/// この画面の primary は文字と同じ色なので、下線を常に引いてリンクと分かるようにする
fn link(
    id: &'static str,
    label: &'static str,
    url: &'static str,
    cx: &mut Context<SettingsView>,
) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .text_sm()
        .underline()
        .cursor_pointer()
        .child(text(label))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Err(error) = cx.global_mut::<crate::hooks::Hooks>().0.open_url(url) {
                log::warn!("couldn't open {url}: {error}");
                this.show_error(Msg::LicensesOpenFailed.text(super::lang(cx)).into(), cx);
            }
        }))
}

impl SettingsView {
    pub(crate) fn render_about(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = lang(cx);
        let muted = cx.theme().muted_foreground;
        let header = div()
            .id("about-header")
            .test_support()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .text_center()
            .child(img(app_icon()).size_16())
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(text(app_name(lang))),
            )
            .child(text(Msg::SettingsAppCatchphrase.text(lang)))
            .child(
                div().text_color(muted).child(text(
                    Msg::SettingsVersion
                        .fmt(lang, &[("version", &env!("CARGO_PKG_VERSION").to_owned())]),
                )),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(link("terms", Msg::SettingsTerms.text(lang), TERMS_URL, cx))
                    .child(link(
                        "privacy",
                        Msg::SettingsPrivacy.text(lang),
                        PRIVACY_URL,
                        cx,
                    ))
                    .child(link(
                        "contact",
                        Msg::SettingsContact.text(lang),
                        CONTACT_URL,
                        cx,
                    )),
            );
        let (reveal, reveal_label) = reveal_log_labels(lang);
        let rows = vec![
            row("manual", false, cx)
                .child(super::field(
                    Msg::SettingsManual.text(lang),
                    outline_button("manual-show", Msg::SettingsManualShow.text(lang))
                        .on_click(|_, _, cx| crate::windows::open_manual(cx)),
                ))
                .into_any_element(),
            row("log", false, cx)
                .child(super::field(
                    Msg::SettingsLog.text(lang),
                    outline_button("log-reveal", reveal)
                        .accessibility_label(reveal_label)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Err(error) = actions::reveal_log(cx) {
                                log::warn!("couldn't reveal the log: {error}");
                                this.show_error(
                                    Msg::SettingsFailed.text(super::lang(cx)).into(),
                                    cx,
                                );
                            }
                        })),
                ))
                .into_any_element(),
            row("backup", false, cx)
                .child(super::field(
                    Msg::SettingsBackup.text(lang),
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            outline_button("backup-now", Msg::SettingsBackupNow.text(lang))
                                .on_click(cx.listener(|this, _, _, cx| this.back_up(cx))),
                        )
                        .child(
                            outline_button(
                                "backup-restore-open",
                                Msg::SettingsBackupRestoreOpen.text(lang),
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.backup_notice = None;
                                    this.open_backups(window, cx);
                                },
                            )),
                        ),
                ))
                .when_some(self.backup_notice.clone(), |this, notice| {
                    this.child(
                        div()
                            .id("backup-notice")
                            .test_support()
                            .child(description(notice, cx)),
                    )
                })
                .into_any_element(),
            row("licenses", false, cx)
                .child(super::field(
                    Msg::SettingsLicenses.text(lang),
                    outline_button("licenses-show", Msg::SettingsLicensesShow.text(lang))
                        .on_click(|_, _, cx| crate::windows::open_licenses(cx)),
                ))
                .into_any_element(),
        ];
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(header)
            .child(section(None, rows, cx))
    }

    fn back_up(&mut self, cx: &mut Context<Self>) {
        self.backup_notice = None;
        let lang = lang(cx);
        match actions::back_up_now(cx) {
            Ok(written) => {
                self.backup_notice = Some(
                    if written {
                        Msg::SettingsBackupDone
                    } else {
                        Msg::SettingsBackupUnchanged
                    }
                    .text(lang)
                    .into(),
                )
            }
            Err(error) => {
                log::warn!("couldn't back up settings: {error}");
                self.error = Some(Msg::SettingsFailed.text(lang).into());
            }
        }
        cx.notify();
    }

    /// バックアップから戻す（docs/config.md「バックアップ」）。新しい順に並べ、戻すと今の設定から変わる所を添える。
    /// 一覧が長くても窓に収まるよう、題名とボタンを残して中身だけを送る
    pub(crate) fn open_backups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = lang(cx);
        let state = Rc::new(RefCell::new(BackupDialog::default()));
        state.borrow_mut().load(None, cx);
        let scroll = ScrollHandle::new();
        window.open_dialog(cx, move |dialog, window, cx| {
            let theme = cx.theme().clone();
            let current = state.borrow();
            let selected = current.selected.clone();
            let mut list = div()
                .id("backups")
                .test_support()
                .flex()
                .flex_col()
                .gap_4()
                .max_h(window.viewport_size().height - px(220.))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(text(Msg::BackupRestoreDescription.text(lang))),
                )
                .when_some(current.notice.clone(), |this, notice| {
                    this.child(
                        div()
                            .id("backup-dialog-notice")
                            .test_support()
                            .text_sm()
                            .child(text(notice)),
                    )
                })
                .when(current.backups.is_empty(), |this| {
                    this.child(
                        div()
                            .id("backups-empty")
                            .test_support()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(text(Msg::BackupRestoreEmpty.text(lang))),
                    )
                });
            for (index, backup) in current.backups.iter().enumerate() {
                let changes = restore_change_text(&backup.changes, lang);
                // 今と同じ設定には、戻しても何も変わらないので選ばせない
                let same = backup.changes.is_empty();
                let checked = selected.as_deref() == Some(backup.name.as_str());
                let name = backup.name.clone();
                let pick = state.clone();
                list = list.child(
                    div()
                        .id(("backup", index))
                        .test_support()
                        .flex()
                        .gap_3()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .text_sm()
                        .border_color(if checked { theme.primary } else { theme.border })
                        .when(same, |this| this.text_color(theme.muted_foreground))
                        .when(!same, |this| {
                            this.cursor_pointer().on_click(move |_, window, _| {
                                pick.borrow_mut().selected = Some(name.clone());
                                window.refresh();
                            })
                        })
                        .child(
                            div()
                                .flex_none()
                                .mt_0p5()
                                .size_4()
                                .rounded_full()
                                .border_1()
                                .border_color(if checked { theme.primary } else { theme.input })
                                .when(checked, |this| {
                                    this.child(
                                        div().m(px(3.)).size_2().rounded_full().bg(theme.primary),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .child(text(backup_date(backup, lang)))
                                .when(same, |this| {
                                    this.child(text(Msg::BackupRestoreSame.text(lang)))
                                })
                                .children(
                                    [changes.changes, changes.removes, changes.brings_back]
                                        .into_iter()
                                        .flatten()
                                        .map(|line| {
                                            div()
                                                .text_color(theme.muted_foreground)
                                                .child(text(line))
                                        }),
                                ),
                        ),
                );
            }
            let restore_state = state.clone();
            dialog
                .w(px(512.))
                .title(text(Msg::BackupRestoreTitle.text(lang)))
                .child(list)
                .footer(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("backup-cancel")
                                .outline()
                                .child(text(Msg::CommonCancel.text(lang)))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("backup-restore")
                                .primary()
                                .disabled(selected.is_none())
                                .child(text(Msg::BackupRestoreConfirm.text(lang)))
                                .on_click(move |_, window, cx| {
                                    let Some(name) = restore_state.borrow().selected.clone() else {
                                        return;
                                    };
                                    let result = actions::restore_backup(cx, &name);
                                    let lang = crate::settings::lang(cx);
                                    let mut state = restore_state.borrow_mut();
                                    match result {
                                        // 閉じずに一覧を読み直し、戻せたことと、戻す前の設定がいちばん上に増えたことを見せる
                                        Ok(()) => state
                                            .load(Some(Msg::BackupRestored.text(lang).into()), cx),
                                        Err(code)
                                            if code == error_codes::BACKUP_RESTORE_PARTIAL =>
                                        {
                                            state.load(
                                                Some(Msg::BackupRestorePartial.text(lang).into()),
                                                cx,
                                            )
                                        }
                                        Err(code) => {
                                            state.notice = Some(settings_failure(&code, lang))
                                        }
                                    }
                                    window.refresh();
                                }),
                        ),
                )
        });
    }
}
