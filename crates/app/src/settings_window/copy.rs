//! 設定の「コピーの整え」。末尾の空白・クリップボードの履歴・文字を揃える・置き換え辞書
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::Input,
        switch::Switch,
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    i18n::Lang,
    messages::Msg,
    text::{CharWidths, KatakanaWidth, PunctuationStyle, Replacement, WidthStyle},
    ui::list_filter::{shown_rows, shows_filter},
};

use super::{
    SettingsView, description, general::choices, general::modified, lang, row, section, text,
};
use crate::settings::Settings;

const PUNCTUATION: [PunctuationStyle; 3] = [
    PunctuationStyle::Keep,
    PunctuationStyle::Kutouten,
    PunctuationStyle::Comma,
];
const WIDTHS: [WidthStyle; 3] = [WidthStyle::Keep, WidthStyle::Full, WidthStyle::Half];
const KATAKANA: [KatakanaWidth; 2] = [KatakanaWidth::Keep, KatakanaWidth::Full];

/// 句読点の揃え方の名前。記号そのものが選択肢なので、文言にはしない
fn punctuation_name(style: PunctuationStyle, lang: Lang) -> String {
    match style {
        PunctuationStyle::Keep => Msg::SettingsCharWidthKeep.text(lang).into(),
        PunctuationStyle::Kutouten => "、。".into(),
        PunctuationStyle::Comma => "，．".into(),
    }
}

fn width_name(style: WidthStyle, lang: Lang) -> String {
    match style {
        WidthStyle::Keep => Msg::SettingsCharWidthKeep,
        WidthStyle::Full => Msg::SettingsCharWidthFull,
        WidthStyle::Half => Msg::SettingsCharWidthHalf,
    }
    .text(lang)
    .into()
}

fn katakana_name(style: KatakanaWidth, lang: Lang) -> String {
    match style {
        KatakanaWidth::Keep => Msg::SettingsCharWidthKeep,
        KatakanaWidth::Full => Msg::SettingsCharWidthFull,
    }
    .text(lang)
    .into()
}

/// 文字の種類の行（ラベルと選択肢）
fn width_line(label: &str, group: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_sm().child(text(label.to_owned())))
        .child(group)
}

/// 絞り込みの欄。欄の意味は名前と虫眼鏡で示す
pub(crate) fn list_filter(
    id: &'static str,
    input: &Entity<gpui_kit::component::input::InputState>,
    label: &str,
) -> impl IntoElement + use<> {
    div().id(id).test_support().child(
        Input::new(input)
            .small()
            .prefix(Icon::new(IconName::Search).size_4())
            .aria_label(label.to_owned()),
    )
}

impl SettingsView {
    pub(crate) fn render_copy(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = lang(cx);
        let config = cx.global::<Settings>().config.clone();
        let weak = cx.entity().downgrade();
        let trim = self.switch_row(
            "trim-trailing",
            "trim_trailing_whitespace",
            Msg::SettingsTrimTrailing,
            config.trim_trailing_whitespace,
            |config, value| config.trim_trailing_whitespace = value,
            cx,
        );
        let exclude = row(
            "exclude-history",
            modified(&config, "exclude_from_clipboard_history"),
            cx,
        )
        .child(super::field(
            Msg::SettingsExcludeHistory.text(lang),
            Switch::new("exclude-history-switch")
                .checked(config.exclude_from_clipboard_history)
                .accessibility_label(Msg::SettingsExcludeHistory.text(lang))
                .on_change(cx.listener(|this, enabled: &bool, _, cx| {
                    let enabled = *enabled;
                    this.save(cx, move |config| {
                        config.exclude_from_clipboard_history = enabled
                    });
                })),
        ))
        // 結果が見えにくい設定なので、オンにした結果を1文で出す
        .child(description(
            Msg::SettingsExcludeHistoryDescription.text(lang),
            cx,
        ));

        // 句読点は幅でなく形を選ぶ。「、。」と「，．」はどちらも全角で、「、。」にはふつうに使う半角が無いため
        let view = weak.clone();
        let mut widths = row("char-width", modified(&config, "char_width"), cx)
            .child(
                div()
                    .text_sm()
                    .child(text(Msg::SettingsCharWidth.text(lang))),
            )
            .child(width_line(
                Msg::SettingsCharWidthPunctuation.text(lang),
                choices(
                    "punctuation",
                    &PUNCTUATION,
                    config.punctuation_style,
                    |style| punctuation_name(style, lang),
                    move |style, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.save(cx, move |config| config.punctuation_style = style);
                        });
                    },
                ),
            ));
        type Get = fn(&CharWidths) -> WidthStyle;
        type Set = fn(&mut CharWidths, WidthStyle);
        let kinds: [(&'static str, Msg, Get, Set); 4] = [
            (
                "alphabet",
                Msg::SettingsCharWidthAlphabet,
                |w| w.alphabet,
                |w, v| w.alphabet = v,
            ),
            (
                "digit",
                Msg::SettingsCharWidthDigit,
                |w| w.digit,
                |w, v| w.digit = v,
            ),
            (
                "space",
                Msg::SettingsCharWidthSpace,
                |w| w.space,
                |w, v| w.space = v,
            ),
            (
                "symbol",
                Msg::SettingsCharWidthSymbol,
                |w| w.symbol,
                |w, v| w.symbol = v,
            ),
        ];
        for (id, label, get, set) in kinds {
            let view = weak.clone();
            widths = widths.child(width_line(
                label.text(lang),
                choices(
                    id,
                    &WIDTHS,
                    get(&config.char_widths),
                    |style| width_name(style, lang),
                    move |style, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.save(cx, move |config| set(&mut config.char_widths, style));
                        });
                    },
                ),
            ));
        }
        // カタカナは全角に揃えるだけ
        let view = weak.clone();
        widths = widths.child(width_line(
            Msg::SettingsCharWidthKatakana.text(lang),
            choices(
                "katakana",
                &KATAKANA,
                config.char_widths.katakana,
                |style| katakana_name(style, lang),
                move |style, _, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.save(cx, move |config| config.char_widths.katakana = style);
                    });
                },
            ),
        ));

        div().child(section(
            None,
            vec![
                trim,
                exclude.into_any_element(),
                widths.into_any_element(),
                self.render_replacements(cx),
            ],
            cx,
        ))
    }

    /// 置き換え辞書。1行が1件。並び順は登録した順で、画面では入れ替えられない
    fn render_replacements(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let lang = lang(cx);
        let query = self.replacement_filter.read(cx).value().to_string();
        let matched = self.replacement_matched.clone();
        let shown: Vec<_> = shown_rows(&self.replacements.rows, matched.as_ref())
            .into_iter()
            .cloned()
            .collect();
        let muted = cx.theme().muted_foreground;
        let mut rows = div()
            .id("replacements")
            .test_support()
            .flex()
            .flex_col()
            .gap_2();
        for row_item in &shown {
            let key = row_item.key;
            let Some(inputs) = self.replacement_inputs.get(&key) else {
                continue;
            };
            let from = row_item.item.from.trim().to_owned();
            let (enabled_label, remove_label) = if from.is_empty() {
                (
                    Msg::SettingsReplacementsEnabledUnnamed
                        .text(lang)
                        .to_owned(),
                    Msg::SettingsReplacementsRemoveUnnamed.text(lang).to_owned(),
                )
            } else {
                (
                    Msg::SettingsReplacementsEnabled.fmt(lang, &[("from", &from)]),
                    Msg::SettingsReplacementsRemove.fmt(lang, &[("from", &from)]),
                )
            };
            rows = rows.child(crate::reveal::target(
                ("reveal-replacement", key),
                div()
                    .id(("replacement", key))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&inputs.from)
                                .small()
                                .aria_label(Msg::SettingsReplacementsFrom.text(lang)),
                        ),
                    )
                    .child(Icon::new(Lucide::ArrowRight).size_4().text_color(muted))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&inputs.to)
                                .small()
                                .aria_label(Msg::SettingsReplacementsTo.text(lang)),
                        ),
                    )
                    .child(
                        Switch::new(("replacement-enabled", key))
                            .checked(row_item.item.enabled)
                            .accessibility_label(enabled_label)
                            .on_change(cx.listener(move |this, enabled: &bool, _, cx| {
                                if let Some(row) =
                                    this.replacements.rows.iter_mut().find(|row| row.key == key)
                                {
                                    row.item.enabled = *enabled;
                                    this.save_replacements(cx);
                                }
                            })),
                    )
                    .child(
                        Button::new(("replacement-remove", key))
                            .ghost()
                            .small()
                            .icon(Icon::new(Lucide::Trash))
                            .accessibility_label(remove_label)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(index) =
                                    this.replacements.rows.iter().position(|row| row.key == key)
                                {
                                    this.replacements.remove(index);
                                    this.save_replacements(cx);
                                    this.sync_row_inputs(window, cx);
                                }
                            })),
                    ),
            ));
        }
        row("replacements-row", false, cx)
            .child(
                div()
                    .min_h_8()
                    .flex()
                    .items_center()
                    .text_sm()
                    .child(text(Msg::SettingsReplacements.text(lang))),
            )
            .when(shows_filter(self.replacements.rows.len(), &query), |this| {
                this.child(list_filter(
                    "replacements-filter",
                    &self.replacement_filter,
                    Msg::SettingsReplacementsFilter.text(lang),
                ))
            })
            .map(|this| {
                if matched.is_some() && shown.is_empty() {
                    this.child(
                        div()
                            .id("replacements-no-match")
                            .test_support()
                            .px_1()
                            .text_sm()
                            .text_color(muted)
                            .child(text(Msg::SettingsFilterNoMatch.text(lang))),
                    )
                } else if !shown.is_empty() {
                    this.child(rows)
                } else {
                    this
                }
            })
            .child(
                div().child(crate::reveal::target(
                    "reveal-replacements-add",
                    Button::new("replacements-add")
                        .outline()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .child(text(Msg::SettingsReplacementsAdd.text(lang)))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.add_replacement(window, cx)),
                        ),
                )),
            )
            .into_any_element()
    }

    /// 行を足し、置き換える前の欄へフォーカスを移す。足した行が絞り込みで隠れないよう、絞り込みを解く
    fn add_replacement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filter = self.replacement_filter.clone();
        self.set_input(&filter, String::new(), window, cx);
        self.replacement_matched = None;
        let (row, saved) = self.replacements.add_blank(Replacement {
            from: String::new(),
            to: String::new(),
            enabled: true,
        });
        // 置き換える前の文字列が空の行は何もしないので、書きかけのまま保存してよい
        if saved {
            self.save_replacements(cx);
        }
        self.sync_row_inputs(window, cx);
        if let Some(inputs) = self.replacement_inputs.get(&row.key) {
            self.focus_next = Some(inputs.from.read(cx).focus_handle(cx));
        }
        cx.notify();
    }
}
