//! 設定の「テキストの見た目」。フォント・文字の大きさ・文字色・入力欄の案内
use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _,
        color_picker::ColorPicker,
        input::{Input, Textarea},
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::messages::Msg;

use super::{
    ColorTheme, SettingsView, description, field_error, general::modified, lang, outline_button,
    row, section, text,
};
use crate::settings::Settings;

impl SettingsView {
    pub(crate) fn render_text(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = lang(cx);
        let config = cx.global::<Settings>().config.clone();
        let muted = cx.theme().muted_foreground;
        let font = row("text-font", modified(&config, "text_font"), cx)
            .child(
                div()
                    .text_sm()
                    .child(text(Msg::SettingsDraftFont.text(lang))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div().min_w(px(160.)).flex_1().child(
                            Input::new(&self.font_family)
                                .small()
                                .aria_label(Msg::SettingsDraftFont.text(lang)),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(text(Msg::SettingsDraftFontSize.text(lang))),
                            )
                            .child(
                                div().w(px(80.)).child(
                                    Input::new(&self.font_size)
                                        .small()
                                        .aria_label(Msg::SettingsDraftFontSize.text(lang)),
                                ),
                            ),
                    ),
            )
            .child(description(
                Msg::SettingsDraftFontDescription.text(lang),
                cx,
            ));

        let mut colors = div().flex().flex_col().gap_2();
        for theme in ColorTheme::ALL {
            let index = theme as usize;
            let (label, pick) = match theme {
                ColorTheme::Light => (
                    Msg::SettingsDraftTextColorLight,
                    Msg::SettingsDraftTextColorPickLight,
                ),
                ColorTheme::Dark => (
                    Msg::SettingsDraftTextColorDark,
                    Msg::SettingsDraftTextColorPickDark,
                ),
            };
            let error = self.colors[index].error.clone();
            colors = colors.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().text_sm().child(text(label.text(lang))))
                            // 色見本は #rrggbb しか扱えないので、既定のときは標準の色を見せる
                            .child(
                                ColorPicker::new(&self.colors[index].picker)
                                    .small()
                                    .accessibility_label(pick.text(lang)),
                            )
                            .child(
                                div().w(px(112.)).flex_none().child(
                                    Input::new(&self.colors[index].input)
                                        .small()
                                        .font_family(cx.theme().mono_font_family.clone())
                                        .aria_label(label.text(lang)),
                                ),
                            ),
                    )
                    .when_some(error, |this, error| {
                        this.child(field_error(
                            SharedString::from(format!("text-color-error-{}", theme.id())),
                            error,
                            cx,
                        ))
                    }),
            );
        }
        let color = row("text-color", modified(&config, "text_color"), cx)
            .child(
                div()
                    .text_sm()
                    .child(text(Msg::SettingsDraftTextColor.text(lang))),
            )
            .child(colors);

        let guidance = row("input-guidance", modified(&config, "input_guidance"), cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h_8()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .child(text(Msg::SettingsDraftGuidance.text(lang))),
                    )
                    // 既定のままなら戻すものがないので押せなくする
                    .child(
                        outline_button(
                            "guidance-reset",
                            Msg::SettingsDraftGuidanceReset.text(lang),
                        )
                        .disabled(self.guidance_value.is_none())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.reset_guidance(window, cx)),
                        ),
                    ),
            )
            .child(
                div().h(px(96.)).child(
                    Textarea::new(&self.guidance)
                        .small()
                        .aria_label(Msg::SettingsDraftGuidance.text(lang)),
                ),
            );

        div().child(section(
            None,
            vec![
                font.into_any_element(),
                color.into_any_element(),
                guidance.into_any_element(),
            ],
            cx,
        ))
    }
}
