//! テキストウィンドウの上に浮かべて出す、名前と本文の組を選ぶ一覧。
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Icon, IconName,
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    config::Snippet,
    draft_keys::Platform,
    i18n::Lang,
    messages::Msg,
    ui::{
        history::{HistoryItem, history_preview},
        keys::{has_no_modifiers, is_ime_key},
        snippets::{filter_snippets, first_line, snippet_label, snippet_preview},
    },
};

/// 一度に描く項目の数。履歴は何千件にもなり、全部を描くと打つたびに待たされるので、端に近づいたら続きを描く
const RENDER_STEP: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteKind {
    Snippets,
    History,
}

/// 一覧で選んだもの
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Snippet(String),
    /// 選んだ履歴の本文
    History(String),
    /// 末尾の「テキストを定型文に登録」。名前は絞り込みの欄に打った文字
    Register {
        name: String,
    },
}

pub enum PaletteEvent {
    Pick(Picked),
    Close,
}

/// 定型文に登録する文。一覧を出したときに選んでいた範囲か、入力欄の中身全体
pub struct RegisterTarget {
    pub text: String,
    pub selected: bool,
}

struct Row {
    label: String,
    preview: String,
    pinned: bool,
    action: bool,
    picked: Picked,
}

pub struct Palette {
    kind: PaletteKind,
    lang: Lang,
    snippets: Vec<Snippet>,
    history: Vec<HistoryItem>,
    target: Option<RegisterTarget>,
    /// 一覧が空のときの案内（定型文は設定を開くキーを差し込むので、出す側が作る）
    empty_message: String,
    filter: Entity<InputState>,
    active: usize,
    rendered: usize,
    scroll: ScrollHandle,
    _subscription: Subscription,
}

impl EventEmitter<PaletteEvent> for Palette {}

impl Palette {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: PaletteKind,
        lang: Lang,
        snippets: Vec<Snippet>,
        history: Vec<HistoryItem>,
        target: Option<RegisterTarget>,
        empty_message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&filter, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                // 絞り込みを変えたら、先頭を選んだ状態に戻す
                this.active = 0;
                this.rendered = RENDER_STEP;
                this.scroll.set_offset(Point::default());
                cx.notify();
            }
        });
        window.focus(&filter.read(cx).focus_handle(cx), cx);
        Self {
            kind,
            lang,
            snippets: snippets.into_iter().filter(|s| s.enabled).collect(),
            history,
            target,
            empty_message,
            filter,
            active: 0,
            rendered: RENDER_STEP,
            scroll: ScrollHandle::new(),
            _subscription: subscription,
        }
    }

    pub fn kind(&self) -> PaletteKind {
        self.kind
    }

    /// 絞り込みの欄で IME が変換中か
    pub fn is_composing(&self, cx: &App) -> bool {
        self.filter.read(cx).is_composing()
    }

    /// テストから、描いている項目の名前を読む
    #[cfg(test)]
    pub(crate) fn labels(&self, cx: &App) -> Vec<String> {
        self.rows(cx).2.into_iter().map(|row| row.label).collect()
    }

    /// テストから、描いている項目にピン留めの印を付けるかを読む
    #[cfg(test)]
    pub(crate) fn pins(&self, cx: &App) -> Vec<bool> {
        self.rows(cx).2.into_iter().map(|row| row.pinned).collect()
    }

    #[cfg(test)]
    pub(crate) fn filter_for_test(&self) -> Entity<InputState> {
        self.filter.clone()
    }

    #[cfg(test)]
    pub(crate) fn scroll_for_test(&self) -> ScrollHandle {
        self.scroll.clone()
    }

    #[cfg(test)]
    pub(crate) fn status_for_test(&self, cx: &App) -> Option<String> {
        self.status(cx)
    }

    pub fn query(&self, cx: &App) -> String {
        self.filter.read(cx).value().to_string()
    }

    /// 一覧の上に出す案内。当たる項目がなければ、操作の項目があっても出す
    fn status(&self, cx: &App) -> Option<String> {
        let (usable, matched, _) = self.rows(cx);
        (matched == 0).then(|| {
            if usable == 0 {
                self.empty_message.clone()
            } else {
                labels(self.kind).2.text(self.lang).to_string()
            }
        })
    }

    /// 絞り込んだ項目の数と、描く項目（末尾の操作の項目を含む）
    fn rows(&self, cx: &App) -> (usize, usize, Vec<Row>) {
        let query = self.query(cx);
        let (usable, matched, mut rows): (usize, usize, Vec<Row>) = match self.kind {
            PaletteKind::Snippets => {
                let filtered = filter_snippets(&self.snippets, &query);
                let usable = filter_snippets(&self.snippets, "").len();
                let rows = filtered
                    .iter()
                    .take(self.rendered)
                    .map(|snippet| Row {
                        label: snippet_label(*snippet).into(),
                        preview: snippet_preview(*snippet).into(),
                        pinned: false,
                        action: false,
                        picked: Picked::Snippet(snippet.body.clone()),
                    })
                    .collect();
                (usable, filtered.len(), rows)
            }
            PaletteKind::History => {
                let filtered = filter_snippets(&self.history, &query);
                let usable = filter_snippets(&self.history, "").len();
                let rows = filtered
                    .iter()
                    .take(self.rendered)
                    .map(|item| Row {
                        label: snippet_label(*item).into(),
                        preview: history_preview(&item.body, &query),
                        pinned: item.pinned,
                        action: false,
                        picked: Picked::History(item.body.clone()),
                    })
                    .collect();
                (usable, filtered.len(), rows)
            }
        };
        // 操作の項目は末尾に置くので、描いていない項目が残る間は出さない
        if self.rendered >= matched
            && let Some(row) = self.register_row(&query)
        {
            rows.push(row);
        }
        (usable, matched, rows)
    }

    /// 末尾に添える「テキストを定型文に登録」。登録するものがなければ出さない
    fn register_row(&self, query: &str) -> Option<Row> {
        let target = self.target.as_ref()?;
        if target.text.trim().is_empty() {
            return None;
        }
        let name = query.trim().to_string();
        let lang = self.lang;
        let label = match (target.selected, name.is_empty()) {
            (true, false) => Msg::SnippetsRegisterSelectionNamed.fmt(lang, &[("name", &name)]),
            (true, true) => Msg::SnippetsRegisterSelection.text(lang).into(),
            (false, false) => Msg::SnippetsRegisterDraftNamed.fmt(lang, &[("name", &name)]),
            (false, true) => Msg::SnippetsRegisterDraft.text(lang).into(),
        };
        Some(Row {
            label,
            preview: first_line(&target.text).into(),
            pinned: false,
            action: true,
            picked: Picked::Register { name },
        })
    }

    fn render_more(&mut self, cx: &App) {
        let (_, matched, _) = self.rows(cx);
        if self.rendered < matched {
            self.rendered += RENDER_STEP;
        }
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let (_, _, rows) = self.rows(cx);
        if let Some(row) = rows.into_iter().nth(index) {
            cx.emit(PaletteEvent::Pick(row.picked));
        }
    }

    /// 一覧の中のキー。テキストウィンドウ（draft_view.rs）が、絞り込みの欄に割り当てた操作より先に受けて渡す。
    /// 開くキーで閉じるのはテキストウィンドウの側
    pub(crate) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composing = self.filter.read(cx).is_composing();
        let event = crate::keys::from_gpui(event, None, composing);
        // IME が処理したキーは、変換の操作なので横取りしない
        if is_ime_key(&event) {
            return;
        }
        // フォーカスを取るのは絞り込みの欄だけなので、Tab で一覧の外（後ろの入力欄）へ抜けないようにする
        if event.key == "Tab" {
            cx.stop_propagation();
            return;
        }
        // 修飾キー付きのキー（Cmd+Enter など）は一覧の操作に使わない
        if !has_no_modifiers(&event) {
            return;
        }
        let (_, _, rows) = self.rows(cx);
        let count = rows.len();
        let selected = self.active.min(count.saturating_sub(1));
        match event.key.as_str() {
            "Escape" => {
                cx.stop_propagation();
                cx.emit(PaletteEvent::Close);
            }
            "ArrowDown" | "ArrowUp" => {
                cx.stop_propagation();
                if count == 0 {
                    return;
                }
                self.active = if event.key == "ArrowDown" {
                    (selected + 1).min(count - 1)
                } else {
                    selected.saturating_sub(1)
                };
                if self.active + 1 >= count {
                    self.render_more(cx);
                }
                self.scroll.scroll_to_item(self.active);
                cx.notify();
            }
            "Enter" => {
                cx.stop_propagation();
                if count > 0 {
                    self.pick(selected, cx);
                }
            }
            _ => {}
        }
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang;
        let (list_label, search_label, _) = labels(self.kind);
        let status = self.status(cx);
        let (_, _, rows) = self.rows(cx);
        let selected = self.active.min(rows.len().saturating_sub(1));
        let has_icons = rows.iter().any(|row| row.pinned || row.action);
        let theme = cx.theme().clone();
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .pt_2()
            // 下は、テキストウィンドウの下の列に重ならないよう空ける。
            // ADR: 高さをウィンドウの大きさから決めない。GNOME では、影・枠線・タイトルバーもウィンドウの中に描くため（docs/platform.md「Linux のそのほか」）
            .pb(px(64.))
            // 後ろの薄い幕。押すと一覧を閉じる
            .child(
                div()
                    .id("palette-backdrop")
                    .test_support()
                    .absolute()
                    .inset_0()
                    .bg(theme.background.opacity(0.5))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                            cx.emit(PaletteEvent::Close);
                        }),
                    ),
            )
            .child(
                div()
                    .id("palette")
                    .test_support()
                    .role(Role::Group)
                    .aria_label(list_label.text(lang))
                    .relative()
                    .flex()
                    .flex_col()
                    .w(relative(0.9))
                    .max_w(px(512.))
                    .overflow_hidden()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .text_color(theme.popover_foreground)
                    .shadow_lg()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .border_b_1()
                            .border_color(theme.border)
                            .child(
                                Icon::new(IconName::Search)
                                    .size_4()
                                    .text_color(theme.muted_foreground),
                            )
                            // プレースホルダーは置かない。欄の意味は名前と虫眼鏡で示す
                            .child(
                                Input::new(&self.filter)
                                    .appearance(false)
                                    .aria_label(search_label.text(lang))
                                    .flex_1(),
                            ),
                    )
                    .children(status.map(|status| {
                        div()
                            .id("palette-status")
                            .test_support()
                            .px_3()
                            .py_6()
                            .text_center()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(status)
                    }))
                    .when(!rows.is_empty(), |this| {
                        this.child(
                            div()
                                .id("palette-list")
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .p_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .on_scroll(cx.listener(|this, _, _, cx| {
                                    let offset = this.scroll.offset().y.abs();
                                    let max = this.scroll.max_offset().y;
                                    // 端の1画面分の手前で続きを描く
                                    if offset + px(400.) >= max {
                                        this.render_more(cx);
                                        cx.notify();
                                    }
                                }))
                                .children(rows.into_iter().enumerate().map(|(index, row)| {
                                    let active = index == selected;
                                    div()
                                        .id(("palette-row", index))
                                        .test_support()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .rounded_md()
                                        .px_2()
                                        .py_1p5()
                                        .when(active, |this| {
                                            this.bg(theme.accent)
                                                .text_color(theme.accent_foreground)
                                        })
                                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                            if this.active != index {
                                                this.active = index;
                                                cx.notify();
                                            }
                                        }))
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| this.pick(index, cx)),
                                        )
                                        .map(|this| {
                                            let icon_color = theme.muted_foreground;
                                            if row.pinned {
                                                this.child(
                                                    div()
                                                        .id(("palette-pinned", index))
                                                        .test_support()
                                                        .role(Role::Image)
                                                        .aria_label(Msg::HistoryPinned.text(lang))
                                                        .flex_none()
                                                        .child(
                                                            Icon::new(Lucide::Pin)
                                                                .size_4()
                                                                .text_color(icon_color),
                                                        ),
                                                )
                                            } else if row.action {
                                                this.child(
                                                    Icon::new(Lucide::BookmarkPlus)
                                                        .size_4()
                                                        .text_color(icon_color),
                                                )
                                            } else if has_icons {
                                                // アイコンのある行と、文字の左端を揃える
                                                this.child(div().size_4().flex_none())
                                            } else {
                                                this
                                            }
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_sm()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .child(row.label),
                                                )
                                                .when(!row.preview.is_empty(), |this| {
                                                    this.child(
                                                        div()
                                                            .truncate()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child(row.preview),
                                                    )
                                                }),
                                        )
                                })),
                        )
                    }),
            )
    }
}

/// 一覧の名前・絞り込みの欄の名前・当たる項目がないときの案内
fn labels(kind: PaletteKind) -> (Msg, Msg, Msg) {
    match kind {
        PaletteKind::Snippets => (Msg::SnippetsList, Msg::SnippetsSearch, Msg::SnippetsNoMatch),
        PaletteKind::History => (Msg::HistoryList, Msg::HistorySearch, Msg::HistoryNoMatch),
    }
}

/// 定型文が1件もないときの案内。設定を開くキーを割り当てていれば添える
pub fn snippets_empty_message(settings_key: &str, platform: Platform, lang: Lang) -> String {
    if settings_key.is_empty() {
        Msg::SnippetsEmptyNoKey.text(lang).into()
    } else {
        Msg::SnippetsEmpty.fmt(
            lang,
            &[(
                "settings",
                &mawok_core::ui::keys::format_keys(settings_key, platform),
            )],
        )
    }
}
