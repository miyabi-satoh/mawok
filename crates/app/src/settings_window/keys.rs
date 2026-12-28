//! 設定の「キー操作」。ホットキーと、テキストウィンドウの操作のキー
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _,
        button::{Button, ButtonVariants as _},
        kbd::Kbd,
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    draft_keys::{DraftAction, DraftKeys, Platform},
    i18n::Lang,
    messages::Msg,
    ui::keys::{DRAFT_ACTIONS_IN_SETTINGS, draft_action_label, format_keys, key_labels},
};

use super::{
    Recording, SettingsView, actions, description, field_error, general::modified, icon_button,
    lang, modified_mark, outline_button, problem_alert, row, section, text,
};
use crate::settings::Settings;

/// 文の中に書くキーの名前。割り当てが無ければ「なし」
pub(super) fn key_name(key: &str, lang: Lang) -> String {
    if key.is_empty() {
        Msg::SettingsKeyNone.text(lang).to_owned()
    } else {
        format_keys(key, Platform::current())
    }
}

/// ホットキーの行の題と、右に寄せたキーの表示
fn hotkey_line(keys: AnyElement, lang: Lang) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .min_h_8()
        .child(
            div()
                .flex_1()
                .text_sm()
                .child(text(Msg::SettingsHotkey.text(lang))),
        )
        .child(div().ml_auto().child(keys))
}

/// キーの表示。キーキャップを並べる。割り当てが無ければ「なし」
pub(crate) fn key_caps(key: &str, lang: Lang, cx: &App) -> Div {
    let platform = Platform::current();
    if key.is_empty() {
        return div()
            .px_1()
            .text_color(cx.theme().muted_foreground)
            .child(text(Msg::SettingsKeyNone.text(lang)));
    }
    div()
        .flex()
        .items_center()
        .gap_0p5()
        .children(key_labels(key, platform).into_iter().map(Kbd::label))
}

impl SettingsView {
    /// 今のキーを出すボタン。キーの表示そのものを押して記録を始める（macOS のシステム設定のキーボードショートカットと同じ）
    fn key_button(
        &self,
        id: impl Into<ElementId>,
        target: Recording,
        key: &str,
        label: String,
        cx: &mut Context<Self>,
    ) -> Button {
        let lang = lang(cx);
        Button::new(id)
            .outline()
            .accessibility_label(label)
            .child(key_caps(key, lang, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.start_recording(target, cx)))
    }

    /// 記録中の表示と、「既定に戻す」「割り当てを解除」。狭い窓でも行に収まるようアイコンにし、名前はツールチップと読み上げで出す
    fn recording_status(
        &self,
        id: &str,
        can_reset: bool,
        can_clear: bool,
        reset: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        clear: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let lang = lang(cx);
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id(SharedString::from(format!("{id}-recording")))
                    .test_support()
                    .flex()
                    .items_center()
                    // ADR: 並ぶボタンと同じ高さにする（gpui-kit の Button の既定の Medium は h_8）
                    .h_8()
                    .px_2p5()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.ring)
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(text(Msg::SettingsHotkeyRecording.text(lang))),
            )
            .child(
                Button::new(SharedString::from(format!("{id}-cancel")))
                    .ghost()
                    .child(text(Msg::CommonCancel.text(lang)))
                    .on_click(cx.listener(|this, _, _, cx| this.stop_recording(cx))),
            )
            .child(
                icon_button(
                    SharedString::from(format!("{id}-reset")),
                    Lucide::RotateCcw,
                    Msg::SettingsKeyResetAction.text(lang),
                )
                .disabled(!can_reset)
                .on_click(cx.listener(move |this, _, _, cx| reset(this, cx))),
            )
            .child(
                icon_button(
                    SharedString::from(format!("{id}-clear")),
                    Lucide::Eraser,
                    Msg::SettingsKeyClearAction.text(lang),
                )
                .disabled(!can_clear)
                .on_click(cx.listener(move |this, _, _, cx| clear(this, cx))),
            )
    }

    pub(crate) fn render_keys(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = lang(cx);
        let platform = Platform::current();
        let settings = cx.global::<Settings>();
        let config = settings.config.clone();
        let hotkey_unavailable = settings.problems.hotkey;
        let by_desktop = cx.global::<crate::hooks::Hooks>().0.hotkey_by_desktop();

        let desktop_hotkey = cx.global::<crate::hooks::Hooks>().0.desktop_hotkey();
        let hotkey_row = if let (true, Some(hotkey)) = (by_desktop, desktop_hotkey) {
            let keys = match hotkey.keys {
                Some(keys) => key_caps(&keys, lang, cx).into_any_element(),
                None => div()
                    .text_sm()
                    .child(text(hotkey.trigger))
                    .into_any_element(),
            };
            row("hotkey", false, cx)
                .child(hotkey_line(keys, lang).when(hotkey.configurable, |this| {
                    this.child(
                        outline_button(
                            "hotkey-configure-desktop",
                            Msg::SettingsHotkeyConfigureDesktop.text(lang),
                        )
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.global_mut::<crate::hooks::Hooks>()
                                .0
                                .configure_desktop_hotkey();
                        })),
                    )
                }))
                .when(!hotkey.configurable, |this| {
                    this.child(description(
                        Msg::SettingsHotkeyChangeInDesktop.text(lang),
                        cx,
                    ))
                })
        } else if by_desktop {
            row("hotkey", false, cx)
                .child(div().text_sm().child(text(Msg::SettingsHotkey.text(lang))))
                .child(description(Msg::SettingsHotkeyByDesktop.text(lang), cx))
                .child(
                    div()
                        .id("hotkey-command")
                        .test_support()
                        .w_auto()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(cx.theme().muted)
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_sm()
                        // 設定のファイルに貼り付けて使うので、選んでコピーできるようにする
                        .child(super::selectable(
                            "hotkey-command-text",
                            format!("mawok {}", mawok_core::launch::TOGGLE_ARG),
                            Vec::new(),
                        )),
                )
        } else {
            let recording = self.recording == Some(Recording::Hotkey);
            let default_hotkey = mawok_core::config::DEFAULT_HOTKEY;
            let current = config.hotkey.clone();
            let control: AnyElement = if recording {
                self.recording_status(
                    "hotkey",
                    current != default_hotkey,
                    !current.is_empty(),
                    |this, cx| this.set_hotkey(mawok_core::config::DEFAULT_HOTKEY, cx),
                    |this, cx| this.set_hotkey("", cx),
                    cx,
                )
                .into_any_element()
            } else {
                let shown = key_name(&current, lang);
                self.key_button(
                    "hotkey-button",
                    Recording::Hotkey,
                    &current,
                    Msg::SettingsHotkeyChangeLabel.fmt(lang, &[("key", &shown)]),
                    cx,
                )
                .into_any_element()
            };
            row("hotkey", modified(&config, "hotkey"), cx)
                .child(hotkey_line(control, lang))
                .when(recording, |this| {
                    this.child(description(
                        Msg::SettingsHotkeyRecordingDescription.text(lang),
                        cx,
                    ))
                })
                .map(|this| {
                    if let Some(error) = self.hotkey_error.clone() {
                        this.child(field_error("hotkey-error", error, cx))
                    } else if hotkey_unavailable && !current.is_empty() && !recording {
                        this.child(problem_alert(
                            "hotkey-problem",
                            Msg::SettingsHotkeyUnregistered
                                .fmt(lang, &[("keys", &format_keys(&current, platform))]),
                        ))
                    } else {
                        this
                    }
                })
        };

        let defaults = DraftKeys::default();
        let mut actions_list = div().flex().flex_col().gap_2();
        for action in DRAFT_ACTIONS_IN_SETTINGS {
            let key = config.text_window_keys.get(action).to_owned();
            let label = draft_action_label(action, lang);
            let modified = modified(
                &config,
                &mawok_core::config::modified_draft_key_name(action),
            );
            let recording = self.recording == Some(Recording::Action(action));
            let control: AnyElement = if recording {
                let default_key = defaults.get(action).to_owned();
                self.recording_status(
                    &format!("action-{}", action.name()),
                    key != default_key,
                    !key.is_empty(),
                    move |this, cx| this.reset_draft_key(action, cx),
                    move |this, cx| this.clear_draft_key(action, cx),
                    cx,
                )
                .into_any_element()
            } else {
                let shown = key_name(&key, lang);
                self.key_button(
                    SharedString::from(format!("key-{}", action.name())),
                    Recording::Action(action),
                    &key,
                    Msg::SettingsKeyChange
                        .fmt(lang, &[("action", &label.to_owned()), ("key", &shown)]),
                    cx,
                )
                .into_any_element()
            };
            let error = self
                .key_error
                .as_ref()
                .filter(|(failed, _)| *failed == action)
                .map(|(_, message)| message.clone());
            actions_list = actions_list.child(crate::reveal::target(
                SharedString::from(format!("reveal-{}", action.name())),
                div()
                    .id(SharedString::from(format!("action-{}", action.name())))
                    .test_support()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .when(modified, |this| {
                        this.child(modified_mark(cx).top_0().bottom_0().left(px(-16.)))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().min_w(px(144.)).text_sm().child(text(label)))
                            .child(div().ml_auto().flex_none().child(control)),
                    )
                    .when_some(error, |this, error| {
                        this.child(field_error(
                            SharedString::from(format!("key-error-{}", action.name())),
                            error,
                            cx,
                        ))
                    })
                    .when(recording, |this| {
                        this.child(description(
                            Msg::SettingsKeysRecordingDescription.text(lang),
                            cx,
                        ))
                    }),
            ));
        }
        let actions_row = row("text-window-keys", false, cx).child(actions_list);
        div().child(section(
            None,
            vec![
                hotkey_row.into_any_element(),
                actions_row.into_any_element(),
            ],
            cx,
        ))
    }

    /// 操作のキーを変える。記録をやめ、止めていたホットキーを戻す
    fn change_draft_key(
        &mut self,
        action: DraftAction,
        key: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.key_error = None;
        self.recording = None;
        let result = actions::set_draft_key(cx, action, key);
        crate::hotkey::resume(cx);
        result
    }

    /// 操作にキーを割り当てる。ほかで使っているなどで割り当てられなければ、変えずにその旨を行に出す
    pub(super) fn assign_draft_key(
        &mut self,
        action: DraftAction,
        key: &str,
        cx: &mut Context<Self>,
    ) {
        if let Err(code) = self.change_draft_key(action, key, cx) {
            self.key_error = Some((action, self.key_message(&code, key, cx)));
        }
        cx.notify();
    }

    fn reset_draft_key(&mut self, action: DraftAction, cx: &mut Context<Self>) {
        self.assign_draft_key(action, DraftKeys::default().get(action), cx);
    }

    fn clear_draft_key(&mut self, action: DraftAction, cx: &mut Context<Self>) {
        let result = self.change_draft_key(action, "", cx);
        self.after_save(&result, cx);
    }
}
