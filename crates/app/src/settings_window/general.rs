//! 設定の「一般」。起動・テキストウィンドウ・表示・設定の保存先
use gpui_kit::{
    base::{ObservedElement, TestSupportExt as _, TestTextExt as _},
    component::{
        ActiveTheme as _, Disableable as _, IconName, Selectable as _, WindowExt as _,
        button::{Button, ButtonGroup, ButtonVariants as _},
        input::Input,
        menu::{DropdownMenu as _, PopupMenuItem},
        slider::Slider,
        switch::Switch,
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    config::{ClearTextAfter, Config, Language, TextWindowDisplay, Theme},
    i18n::Lang,
    messages::Msg,
    settings_files::Unreachable,
    ui::errors::{SettingsProblem, settings_folder_problem, settings_problem_notice},
};

use super::{
    PendingFolder, SettingsView, actions, field, field_error, lang, menu_trigger, outline_button,
    problem_alert, row, saver, section, text,
};
use crate::settings::{ConfigProblem, Settings};

pub(crate) const LANGUAGES: [Language; 3] = [Language::System, Language::Ja, Language::En];
pub(crate) const THEMES: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];
pub(crate) const DISPLAYS: [TextWindowDisplay; 2] =
    [TextWindowDisplay::Last, TextWindowDisplay::Pointer];
pub(crate) const CLEAR_AFTER: [ClearTextAfter; 6] = [
    ClearTextAfter::Never,
    ClearTextAfter::Seconds30,
    ClearTextAfter::Minutes1,
    ClearTextAfter::Minutes5,
    ClearTextAfter::Minutes15,
    ClearTextAfter::Hours1,
];

/// 表示言語の名前。言語の名前はその言語で書くので、表示言語で変えない
pub(crate) fn language_name(language: Language, lang: Lang) -> String {
    match language {
        Language::System => Msg::SettingsLanguageSystem.text(lang).into(),
        Language::Ja => "日本語".into(),
        Language::En => "English".into(),
    }
}

pub(crate) fn theme_name(theme: Theme, lang: Lang) -> &'static str {
    match theme {
        Theme::System => Msg::SettingsThemeSystem.text(lang),
        Theme::Light => Msg::SettingsThemeLight.text(lang),
        Theme::Dark => Msg::SettingsThemeDark.text(lang),
    }
}

fn display_name(display: TextWindowDisplay, lang: Lang) -> &'static str {
    match display {
        TextWindowDisplay::Last => Msg::SettingsDraftDisplayLast.text(lang),
        TextWindowDisplay::Pointer => Msg::SettingsDraftDisplayPointer.text(lang),
    }
}

pub(crate) fn clear_after_name(after: ClearTextAfter, lang: Lang) -> &'static str {
    match after {
        ClearTextAfter::Never => Msg::SettingsClearTextAfterNever.text(lang),
        ClearTextAfter::Seconds30 => Msg::SettingsClearTextAfter30s.text(lang),
        ClearTextAfter::Minutes1 => Msg::SettingsClearTextAfter1m.text(lang),
        ClearTextAfter::Minutes5 => Msg::SettingsClearTextAfter5m.text(lang),
        ClearTextAfter::Minutes15 => Msg::SettingsClearTextAfter15m.text(lang),
        ClearTextAfter::Hours1 => Msg::SettingsClearTextAfter1h.text(lang),
    }
}

/// 既定から変えた設定か（config::modified_settings の名前）
pub(crate) fn modified(config: &Config, name: &str) -> bool {
    mawok_core::config::modified_settings(config)
        .iter()
        .any(|setting| setting == name)
}

/// 並べたボタンから1つを選ぶ欄。選択中の項目を押しても空にしない。
/// ADR: ToggleGroup でなく ButtonGroup にする。ToggleGroup の Toggle は Tab で移ってもフォーカスリングを描かず、
/// どれにいるか見えないため（ButtonGroup は各ボタンを押した状態として読み上げに渡す）
pub(crate) fn choices<T: Copy + PartialEq + 'static>(
    id: &'static str,
    values: &[T],
    current: T,
    name: impl Fn(T) -> String,
    select: impl Fn(T, &mut Window, &mut App) + 'static,
) -> ButtonGroup {
    let values = values.to_vec();
    let mut group = ButtonGroup::new(id).outline();
    for (index, value) in values.iter().enumerate() {
        group = group.child(
            Button::new((id, index))
                .selected(*value == current)
                .label(name(*value)),
        );
    }
    group.on_click(move |clicked, window, cx| {
        if let Some(index) = clicked.first() {
            select(values[*index], window, cx);
        }
    })
}

impl SettingsView {
    /// スイッチ1個の設定の行
    pub(crate) fn switch_row(
        &self,
        id: &'static str,
        name: &str,
        label: Msg,
        checked: bool,
        set: fn(&mut Config, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Self::switch_row_with(
            id,
            name,
            label,
            checked,
            move |this, enabled, cx| {
                this.save(cx, move |config| set(config, enabled));
            },
            cx,
        )
        .into_any_element()
    }

    /// スイッチ1個の設定の行で、切り替えたときの処理を渡すか、下に説明や知らせを足すもの
    pub(crate) fn switch_row_with(
        id: &'static str,
        name: &str,
        label: Msg,
        checked: bool,
        changed: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> ObservedElement<Stateful<Div>> {
        let label = label.text(lang(cx));
        row(id, modified(&cx.global::<Settings>().config, name), cx).child(field(
            label,
            Switch::new(SharedString::from(format!("{id}-switch")))
                .checked(checked)
                .accessibility_label(label)
                .on_change(
                    cx.listener(move |this, enabled: &bool, _, cx| changed(this, *enabled, cx)),
                ),
        ))
    }

    /// 並べたボタンから1つを選ぶ設定の行
    fn choice_row<T: Copy + PartialEq + 'static>(
        (id, choices_id): (&'static str, &'static str),
        name: &str,
        label: Msg,
        (values, current): (&[T], T),
        value_name: impl Fn(T) -> String,
        set: fn(&mut Config, T),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity().downgrade();
        row(id, modified(&cx.global::<Settings>().config, name), cx)
            .child(field(
                label.text(lang(cx)),
                choices(choices_id, values, current, value_name, saver(view, set)),
            ))
            .into_any_element()
    }

    pub(crate) fn render_general(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = lang(cx);
        let settings = cx.global::<Settings>();
        let config = settings.config.clone();
        let autostart_problem = settings.problems.autostart.clone();
        let weak = cx.entity().downgrade();

        let autostart = Self::switch_row_with(
            "autostart",
            "autostart",
            Msg::SettingsAutostart,
            config.autostart,
            Self::set_autostart,
            cx,
        )
        .when_some(autostart_problem, |this, problem| {
            this.child(problem_alert("autostart-problem", problem.message(lang)))
        })
        .into_any_element();

        let mut window_rows = vec![
            self.switch_row(
                "draft-always-on-top",
                "text_window_always_on_top",
                Msg::SettingsDraftAlwaysOnTop,
                config.text_window_always_on_top,
                |config, value| config.text_window_always_on_top = value,
                cx,
            ),
            self.switch_row(
                "hide-draft-on-blur",
                "hide_text_window_on_blur",
                Msg::SettingsHideDraftOnBlur,
                config.hide_text_window_on_blur,
                |config, value| config.hide_text_window_on_blur = value,
                cx,
            ),
            self.switch_row(
                "show-draft-buttons",
                "show_text_window_buttons",
                Msg::SettingsDraftButtons,
                config.show_text_window_buttons,
                |config, value| config.show_text_window_buttons = value,
                cx,
            ),
        ];
        window_rows.push(self.render_opacity_row(&config, cx));
        // Linux では窓の位置をアプリが決められない（Wayland）ので、出すディスプレイは選べない
        if !cfg!(target_os = "linux") {
            window_rows.push(Self::choice_row(
                ("draft-display", "draft-display-choices"),
                "text_window_display",
                Msg::SettingsDraftDisplay,
                (&DISPLAYS, config.text_window_display),
                |value| display_name(value, lang).into(),
                |config, display| config.text_window_display = display,
                cx,
            ));
        }
        let view = weak.clone();
        let opened = weak.clone();
        let current_after = config.clear_text_after;
        window_rows.push(
            row(
                "clear-text-after",
                modified(&config, "clear_text_after"),
                cx,
            )
            .child(field(
                Msg::SettingsClearTextAfter.text(lang),
                Button::new("clear-text-after-select")
                    .outline()
                    // 名前を付けると見えている値が読み上げられないので、選んでいる値も入れる
                    .accessibility_label(Msg::SettingsSelectValue.fmt(
                        lang,
                        &[
                            ("label", &Msg::SettingsClearTextAfter.text(lang)),
                            ("value", &clear_after_name(current_after, lang)),
                        ],
                    ))
                    .child(text(clear_after_name(current_after, lang)))
                    .child(gpui_kit::component::Icon::new(IconName::ChevronDown).size_4())
                    .map(menu_trigger)
                    .dropdown_menu(move |mut menu, _, _| {
                        for after in CLEAR_AFTER {
                            let view = view.clone();
                            menu = menu.item(
                                PopupMenuItem::new(clear_after_name(after, lang))
                                    .checked(after == current_after)
                                    .on_click(move |_, _, cx| {
                                        let _ = view.update(cx, |this, cx| {
                                            this.save(cx, move |config| {
                                                config.clear_text_after = after
                                            });
                                        });
                                    }),
                            );
                        }
                        menu
                    })
                    // メニューを出している間の Esc は、メニューを閉じるのに使う（設定画面は閉じない）
                    .on_open_change(move |open, _, cx| {
                        let open = *open;
                        let _ = opened.update(cx, |this, _| this.menu_open = open);
                    }),
            ))
            .into_any_element(),
        );
        window_rows.push(self.render_history_row(&config, cx));

        let appearance_rows = vec![
            Self::choice_row(
                ("language", "language-choices"),
                "language",
                Msg::SettingsLanguage,
                (&LANGUAGES, config.language),
                |value| language_name(value, lang),
                |config, language| config.language = language,
                cx,
            ),
            Self::choice_row(
                ("theme", "theme-choices"),
                "theme",
                Msg::SettingsTheme,
                (&THEMES, config.theme),
                |value| theme_name(value, lang).into(),
                |config, theme| config.theme = theme,
                cx,
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(section(
                Some(Msg::SettingsSectionStartup.text(lang).into()),
                vec![autostart],
                cx,
            ))
            .child(section(
                Some(Msg::SettingsSectionDraftWindow.text(lang).into()),
                window_rows,
                cx,
            ))
            .child(section(
                Some(Msg::SettingsSectionAppearance.text(lang).into()),
                appearance_rows,
                cx,
            ))
            .child(section(
                Some(Msg::SettingsFolder.text(lang).into()),
                vec![self.render_folder(cx)],
                cx,
            ))
    }

    /// 背景の不透明度のつまみ。100% なら透かさない
    fn render_opacity_row(&self, config: &Config, cx: &mut Context<Self>) -> AnyElement {
        let lang = lang(cx);
        // ドラッグの途中は、離すまで保存しない値を出す
        let opacity = self.opacity.read(cx).value().end().round();
        row(
            "draft-opacity-row",
            modified(config, "text_window_opacity"),
            cx,
        )
        .child(field(
            Msg::SettingsDraftOpacity.text(lang),
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div().id("draft-opacity").test_support().w(px(160.)).child(
                        Slider::new(&self.opacity)
                            .accessibility_label(Msg::SettingsDraftOpacity.text(lang)),
                    ),
                )
                .child(
                    div()
                        .w(px(40.))
                        .text_sm()
                        .text_right()
                        .child(text(format!("{opacity}%"))),
                ),
        ))
        .into_any_element()
    }

    fn render_history_row(&mut self, config: &Config, cx: &mut Context<Self>) -> AnyElement {
        let lang = lang(cx);
        row(
            "draft-history-size",
            modified(config, "text_history_size"),
            cx,
        )
        .child(field(
            Msg::SettingsDraftHistorySize.text(lang),
            div().w(px(80.)).child(
                Input::new(&self.history_size).aria_label(Msg::SettingsDraftHistorySize.text(lang)),
            ),
        ))
        .when_some(self.history_size_error.clone(), |this, error| {
            this.child(field_error("draft-history-size-error", error, cx))
        })
        .child(
            div().child(
                Button::new("clear-history")
                    .danger()
                    .icon(gpui_kit::component::Icon::new(
                        gpui_kit::assets::IconName::Trash,
                    ))
                    .child(text(Msg::SettingsDraftHistoryClear.text(lang)))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.confirm_clear_history(window, cx)),
                    ),
            ),
        )
        .into_any_element()
    }

    /// 「履歴を削除...」の確かめ。取り返しの付かない操作なので、題で問い、本文で何が消えるかを書く
    fn confirm_clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = lang(cx);
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            alert
                .title(Msg::SettingsDraftHistoryClearTitle.text(lang))
                .description(Msg::SettingsDraftHistoryClearDescription.text(lang))
                .show_cancel(true)
                .cancel_text(Msg::CommonCancel.text(lang))
                .ok_text(Msg::SettingsDraftHistoryClearConfirm.text(lang))
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    let _ = view.update(cx, |_, cx| {
                        actions::clear_history(cx);
                        cx.notify();
                    });
                    true
                })
        });
    }

    fn set_autostart(&mut self, enabled: bool, cx: &mut Context<Self>) {
        log::info!("set autostart: {enabled}");
        // 保存できたときだけ OS のログイン項目を変える。順番が逆だと、保存に失敗したときに OS 側だけ変わって残る
        if !self.save(cx, move |config| config.autostart = enabled) {
            return;
        }
        // 開発版は OS のログイン項目を変えない（起動のときに合わせる autostart::settle と同じ）
        let real = cx.global::<crate::hooks::Hooks>().0.use_native_window();
        if real && cfg!(debug_assertions) {
            return;
        }
        let hooks = &mut cx.global_mut::<crate::hooks::Hooks>().0;
        let result = match hooks.autostart() {
            Ok(registered) if registered == enabled => Ok(()),
            Ok(_) => hooks.set_autostart(enabled),
            Err(error) => Err(error.into()),
        };
        // 設定は保存できているので、OS への登録に失敗したことはトレイの ⚠ と行の知らせに出す
        if let Err(error) = &result {
            log::warn!("couldn't configure launch at login: {error}");
        }
        cx.global_mut::<Settings>().problems.autostart = result.err();
        crate::tray::refresh(cx);
        cx.notify();
    }

    /// 設定の保存先の行。節の見出しが「設定の保存先」なので、行の題は付けず、今の場所と操作だけを出す
    fn render_folder(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let lang = lang(cx);
        let settings = cx.global::<Settings>();
        let shown = actions::shown_path(&settings.directory)
            .display()
            .to_string();
        let is_default = settings.device.settings_dir.is_none();
        let problem = settings
            .problems
            .config
            .clone()
            .map(|problem| match problem {
                ConfigProblem::Unreadable(files) => SettingsProblem::Unreadable { files },
                ConfigProblem::NotRead(files) => SettingsProblem::NotRead { files },
                ConfigProblem::Unavailable(Unreachable::Missing(path)) => {
                    SettingsProblem::FolderMissing {
                        path: actions::shown_path(&path).display().to_string(),
                    }
                }
                ConfigProblem::Unavailable(Unreachable::Denied(path)) => {
                    SettingsProblem::AccessNeeded {
                        path: path.display().to_string(),
                    }
                }
            });
        let busy = self.folder_busy || settings.moving();
        row("settings-folder", false, cx)
            .child(
                // 長いパスも窓に収まるよう、区切りで折り返す
                div()
                    .id("settings-folder-path")
                    .test_support()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_sm()
                    .child(path_text(shown.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        outline_button(
                            "settings-folder-change",
                            Msg::SettingsFolderChange.text(lang),
                        )
                        .disabled(busy)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.change_folder(window, cx)),
                        ),
                    )
                    .child(reveal_button(
                        "settings-folder-reveal",
                        reveal_labels(
                            lang,
                            [
                                Msg::SettingsFolderRevealMacos,
                                Msg::SettingsFolderRevealWindows,
                                Msg::SettingsFolderRevealLinux,
                            ],
                        ),
                        actions::reveal_folder,
                        "the settings folder",
                        cx,
                    ))
                    .when(!is_default, |this| {
                        this.child(
                            outline_button(
                                "settings-folder-reset",
                                Msg::SettingsFolderReset.text(lang),
                            )
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.reset_folder(window, cx)),
                            ),
                        )
                    }),
            )
            .when_some(self.folder_error.clone(), |this, error| {
                this.child(field_error("settings-folder-error", error, cx))
            })
            .when_some(problem, |this, problem| {
                let notice = settings_problem_notice(&problem, &shown, lang);
                let access = matches!(problem, SettingsProblem::AccessNeeded { .. });
                this.child(problem_alert("settings-folder-problem", notice))
                    .when(access, |this| {
                        this.child(
                            div().child(
                                outline_button(
                                    "settings-folder-grant",
                                    Msg::SettingsFolderGrantAccess.text(lang),
                                )
                                .disabled(busy)
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.grant_access(window, cx)
                                    }),
                                ),
                            ),
                        )
                    })
            })
            .into_any_element()
    }

    /// 「変更...」。フォルダーを選ぶ窓を出し、替えた先に設定があれば、使うか上書きするかを聞く
    fn change_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folder_error = None;
        // 選ぶ窓が開いている間は押せなくする。OS によっては窓が設定の窓をふさがず、もう一度押すと2つ目が開く
        self.folder_busy = true;
        cx.notify();
        let lang = lang(cx);
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(lang.pick_settings_folder().into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = receiver.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.folder_busy = false;
                let path = match picked {
                    Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.remove(0),
                    Ok(Ok(_)) => {
                        cx.notify();
                        return;
                    }
                    Ok(Err(error)) => {
                        log::warn!("couldn't show the folder picker: {error:#}");
                        this.show_error(Msg::SettingsFailed.text(lang).into(), cx);
                        return;
                    }
                    Err(_) => {
                        cx.notify();
                        return;
                    }
                };
                if path == cx.global::<Settings>().directory {
                    cx.notify();
                    return;
                }
                let bookmark = mawok_core::folder_access::bookmark(&path).unwrap_or_else(|error| {
                    log::warn!("couldn't bookmark {}: {error}", path.display());
                    None
                });
                this.grant_then(
                    path.clone(),
                    true,
                    None,
                    window,
                    cx,
                    move |this, window, cx| this.look_into(Some(path), bookmark, window, cx),
                );
            });
        })
        .detach();
    }

    /// 「既定に戻す」
    fn reset_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folder_error = None;
        let dir = actions::default_dir(cx);
        self.grant_then(dir, false, None, window, cx, |this, window, cx| {
            this.look_into(None, None, window, cx)
        });
    }

    /// 選んだフォルダー（None は既定の保存先）に設定があるかを裏で見て、替える
    pub(crate) fn look_into(
        &mut self,
        path: Option<std::path::PathBuf>,
        bookmark: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.folder_busy = true;
        cx.notify();
        let picked = actions::picked_dir(path, cx);
        cx.spawn_in(window, async move |this, cx| {
            let picked = picked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.folder_busy = false;
                cx.notify();
                this.ask_folder(PendingFolder { picked, bookmark }, window, cx);
            });
        })
        .detach();
    }

    /// `dir` の symlink の先のうち、サンドボックスが読ませないものの許可を、1つずつ求める（macOS）。
    /// 読ませないものが残っていなければ `then` を呼ぶ。取り消されたら何もしない。`granted` は、直前に許可された先
    fn grant_then(
        &mut self,
        dir: std::path::PathBuf,
        chosen: bool,
        granted: Option<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.folder_busy = true;
        cx.notify();
        let denied = actions::denied_target(&dir, chosen, cx);
        cx.spawn_in(window, async move |this, cx| {
            let denied = denied.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.folder_busy = false;
                cx.notify();
                match denied {
                    None => then(this, window, cx),
                    // 許可しても読めない先に、窓を出し続けない
                    Some(target) if granted.as_ref() == Some(&target) => {
                        log::warn!("still can't read {} after granting", target.display());
                    }
                    Some(target) => this.ask_access(target, dir, chosen, window, cx, then),
                }
            });
        })
        .detach();
    }

    /// `target` を読む許可を求め、許可されたら `grant_then` に戻る
    fn ask_access(
        &mut self,
        target: std::path::PathBuf,
        dir: std::path::PathBuf,
        chosen: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.folder_busy = true;
        cx.notify();
        let lang = lang(cx);
        let receiver = prompt_for_grant(&target, lang.grant_access_prompt());
        cx.spawn_in(window, async move |this, cx| {
            let picked = receiver.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.folder_busy = false;
                cx.notify();
                let Some(folder) = picked else {
                    return;
                };
                if mawok_core::folder_access::contains(&folder, &target) {
                    actions::remember_granted_folder(cx, folder);
                    this.grant_then(dir, chosen, Some(target), window, cx, then);
                } else {
                    log::info!(
                        "{} doesn't contain {}; asking again",
                        folder.display(),
                        target.display()
                    );
                    let message = lang.grant_access_wrong_folder(&target.display().to_string());
                    let answer = window.prompt(PromptLevel::Warning, &message, None, &["OK"], cx);
                    cx.spawn_in(window, async move |this, cx| {
                        let _ = answer.await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.grant_then(dir, chosen, None, window, cx, then)
                        });
                    })
                    .detach();
                }
            });
        })
        .detach();
    }

    /// 替え先に設定が無ければ、聞かずにこのデバイスの設定を書いて替える
    fn ask_folder(&mut self, pending: PendingFolder, window: &mut Window, cx: &mut Context<Self>) {
        if !pending.picked.has_settings {
            self.move_folder(pending, false, cx);
            return;
        }
        let lang = lang(cx);
        self.pending_folder = Some(pending.clone());
        let view = cx.entity().downgrade();
        let shown = pending.picked.shown.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let (overwrite, use_existing) = (view.clone(), view.clone());
            let mono = cx.theme().mono_font_family.clone();
            let muted = cx.theme().muted_foreground;
            dialog
                .w(px(512.))
                // 題と閉じるボタンの扱いは「バックアップから戻す」と同じ（about.rs）
                .title(Msg::SettingsFolderHasSettingsTitle.text(lang))
                .close_button(false)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(text(Msg::SettingsFolderHasSettingsDescription.text(lang))),
                        )
                        .child(
                            div()
                                .id("settings-folder-pending")
                                .test_support()
                                .font_family(mono)
                                .text_sm()
                                .child(path_text(shown.clone())),
                        ),
                )
                .on_close({
                    let view = view.clone();
                    move |_, _, cx| {
                        let _ = view.update(cx, |this, _| this.pending_folder = None);
                    }
                })
                // ボタンは縮めずに次の行へ送る。縮めるとラベルがボタンの中で折り返し、決まった高さからはみ出して下の余白が無くなるため
                .footer(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_end()
                        .gap_2()
                        .child(
                            outline_button("settings-folder-cancel", Msg::CommonCancel.text(lang))
                                .flex_none()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("settings-folder-overwrite")
                                .flex_none()
                                .danger()
                                .child(text(Msg::SettingsFolderOverwrite.text(lang)))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = overwrite.update(cx, |this, cx| {
                                        if let Some(pending) = this.pending_folder.take() {
                                            this.move_folder(pending, false, cx);
                                        }
                                    });
                                }),
                        )
                        .child(
                            Button::new("settings-folder-use-existing")
                                .flex_none()
                                .primary()
                                .child(text(Msg::SettingsFolderUseExisting.text(lang)))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = use_existing.update(cx, |this, cx| {
                                        if let Some(pending) = this.pending_folder.take() {
                                            this.move_folder(pending, true, cx);
                                        }
                                    });
                                }),
                        ),
                )
        });
    }

    fn move_folder(&mut self, pending: PendingFolder, use_existing: bool, cx: &mut Context<Self>) {
        self.pending_folder = None;
        self.folder_error = None;
        let moving = actions::set_folder(cx, pending.picked.path, use_existing, pending.bookmark);
        cx.spawn(async move |this, cx| {
            let failed = moving.await.err();
            let shown = this.update(cx, |this, cx| {
                if let Some(code) = &failed {
                    this.folder_error = Some(settings_folder_problem(code, lang(cx)));
                }
                cx.notify();
            });
            if shown.is_err() {
                cx.update(|cx| cx.global_mut::<Settings>().folder_error = failed);
            }
        })
        .detach();
        cx.notify();
    }

    /// 「アクセスを許可...」。今の保存先の symlink の先を読む許可を求め、読めるようになったら読み直す
    fn grant_access(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folder_error = None;
        let settings = cx.global::<Settings>();
        let dir = settings.directory.clone();
        let chosen = settings.device.settings_dir.is_some();
        self.grant_then(dir, chosen, None, window, cx, |_, _, cx| {
            crate::settings::reload(cx)
        });
    }
}

/// symlink の先を読む許可を求める窓。macOS では先の入っているフォルダーを最初の場所にし、利用者は「開く」を
/// 押すだけで済むようにする。案内（`message`）は窓の上に出し、ボタンの名前は「開く」のまま変えない。選んだフォルダーを
/// 返し、取り消されたら None
fn prompt_for_grant(
    target: &std::path::Path,
    message: &str,
) -> impl std::future::Future<Output = Option<std::path::PathBuf>> + 'static {
    #[cfg(target_os = "macos")]
    {
        let receiver = crate::platform::prompt_for_folder(
            &mawok_core::folder_access::grant_start(target),
            message,
        );
        async move { receiver.recv().await.ok().flatten() }
    }
    // サンドボックスは macOS だけで、ほかの OS では denied_target が None なので呼ばれない。窓は出さない
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (target, message);
        std::future::ready(None)
    }
}

/// 「Finder で表示」などのボタンの名前と、読み上げの名前。`spoken` は、読み上げの名前の macOS・Windows・Linux の分
pub(super) fn reveal_labels(lang: Lang, spoken: [Msg; 3]) -> (&'static str, &'static str) {
    let [macos, windows, linux] = spoken;
    let (label, spoken) = if cfg!(target_os = "macos") {
        (Msg::SettingsRevealMacos, macos)
    } else if cfg!(windows) {
        (Msg::SettingsRevealWindows, windows)
    } else {
        (Msg::SettingsRevealLinux, linux)
    };
    (label.text(lang), spoken.text(lang))
}

/// 「Finder で表示」などのボタン。`names` は、ボタンの名前と読み上げの名前。`target` は、開けなかったときにログに書く開く先の名前
pub(super) fn reveal_button(
    id: &'static str,
    names: (&'static str, &'static str),
    reveal: fn(&mut App) -> Task<Result<(), String>>,
    target: &'static str,
    cx: &mut Context<SettingsView>,
) -> Button {
    let (label, spoken) = names;
    outline_button(id, label)
        .accessibility_label(spoken)
        .on_click(cx.listener(move |_, _, _, cx| {
            let revealing = reveal(cx);
            cx.spawn(async move |this, cx| {
                if let Err(error) = revealing.await {
                    log::warn!("couldn't reveal {target}: {error}");
                    let _ = this.update(cx, |this, cx| {
                        this.show_error(Msg::SettingsFailed.text(lang(cx)).into(), cx)
                    });
                }
            })
            .detach();
        }))
}

/// フォルダーのパス。区切り（/・\）の後ろで折り返す。
/// FIX: 行の分け方（UAX #14）は \ の前で分けることがあり、Windows のパスが「C:」だけの行で折り返すので、
/// 区切りの後ろに幅のない空白を入れる。読み上げとテストには元のパスを渡す
fn path_text(path: impl Into<String>) -> impl IntoElement {
    let path: String = path.into();
    let shown: String = path
        .chars()
        .flat_map(|c| {
            let wrap = matches!(c, '/' | '\\').then_some('\u{200B}');
            std::iter::once(c).chain(wrap)
        })
        .collect();
    div()
        .id(SharedString::from(format!("path-{path}")))
        .role(Role::Label)
        .aria_value(path.clone())
        .child(shown)
        .test_text(path)
}
