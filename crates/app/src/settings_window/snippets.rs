//! 設定の「定型文」。
//! ふだんは1件1行（grip・名前と本文の頭・スイッチ・「…」メニュー）で見せ、行を押すと開いて名前と本文を編集する。
//! grip でドラッグ、「…」メニューの移動でも並べ替えられる。絞り込んでいる間は、並びの一部しか見えないので、並べ替えの操作を出さない
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::{Input, Textarea},
        menu::{DropdownMenu as _, PopupMenuItem},
        switch::Switch,
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    messages::Msg,
    ui::{
        list_filter::{shown_rows, shows_filter},
        row_list::RowKey,
        snippets::{first_line, new_snippet, snippet_label},
    },
};

use super::{SettingsView, copy::list_filter, lang, row, section, text};

/// ドラッグしている定型文の行
#[derive(Clone)]
pub(crate) struct DraggedSnippet {
    pub key: RowKey,
    pub label: SharedString,
}

/// ドラッグ中にポインターに付いて動く、行の名前
struct DragPreview(SharedString);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_sm()
            .shadow_md()
            .child(self.0.clone())
    }
}

impl SettingsView {
    pub(crate) fn render_snippets(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = lang(cx);
        let theme = cx.theme().clone();
        let query = self.snippet_filter.read(cx).value().to_string();
        let matched = self.snippet_matched.clone();
        let reorderable = matched.is_none();
        let shown: Vec<_> = shown_rows(&self.snippets.rows, matched.as_ref())
            .into_iter()
            .cloned()
            .collect();
        let count = self.snippets.rows.len();
        let mut list = div()
            .id("snippets")
            .test_support()
            .flex()
            .flex_col()
            .gap_1();
        for row_item in &shown {
            let key = row_item.key;
            let Some(index) = self.snippets.rows.iter().position(|row| row.key == key) else {
                continue;
            };
            let snippet = &row_item.item;
            let open = self.expanded.contains(&key);
            let head = first_line(&snippet.body).to_owned();
            let label = snippet_label(snippet).to_owned();
            let dimmed = !snippet.enabled;
            let name = snippet.name.trim().to_owned();
            let menu_name = if name.is_empty() {
                head.clone()
            } else {
                name.clone()
            };
            let shown_name: SharedString = if !name.is_empty() {
                name.clone().into()
            } else if head.is_empty() {
                // 足した直後の空の行にも、見える名前と読み上げの名前を持たせる
                Msg::SettingsRowEmpty.text(lang).into()
            } else {
                SharedString::default()
            };
            let mut line = div()
                .id(("snippet-line", key))
                .flex()
                .items_center()
                .gap_1();
            if reorderable {
                let dragged = DraggedSnippet {
                    key,
                    label: if label.is_empty() {
                        Msg::SettingsRowEmpty.text(lang).into()
                    } else {
                        label.clone().into()
                    },
                };
                line = line.child(
                    div()
                        .id(("snippet-grip", key))
                        .test_support()
                        .aria_label(Msg::SettingsReorderDrag.text(lang))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size_8()
                        .rounded_md()
                        .cursor_grab()
                        .hover(|this| this.bg(theme.muted))
                        .child(Icon::new(Lucide::GripVertical).size_4())
                        .on_drag(dragged, |dragged, _, _, cx| {
                            cx.stop_propagation();
                            let label = dragged.label.clone();
                            cx.new(|_| DragPreview(label))
                        }),
                );
            }
            line = line
                .child(
                    // 開閉は Tab で移れて Enter・Space で押せるボタンにする
                    Button::new(("snippet-toggle", key))
                        .ghost()
                        .aria_expanded(open)
                        .flex_1()
                        .min_w_0()
                        .h_8()
                        .px_2()
                        .rounded_md()
                        .text_sm()
                        .font_weight(FontWeight::NORMAL)
                        // ボタンは中身を中央に寄せるので、行いっぱいの箱で左に寄せる
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(if open {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .size_4()
                                    .text_color(theme.muted_foreground),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .min_w_0()
                                        .items_center()
                                        .gap_2()
                                        .when(dimmed, |this| this.opacity(0.5))
                                        .when(!shown_name.is_empty(), |this| {
                                            this.child(
                                                div()
                                                    .flex_none()
                                                    .max_w_full()
                                                    .truncate()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .when(name.is_empty(), |this| {
                                                        this.font_weight(FontWeight::NORMAL)
                                                            .text_color(theme.muted_foreground)
                                                    })
                                                    .child(text(shown_name.clone())),
                                            )
                                        })
                                        .when(!head.is_empty(), |this| {
                                            this.child(
                                                div()
                                                    .truncate()
                                                    .text_color(theme.muted_foreground)
                                                    .child(text(head.clone())),
                                            )
                                        }),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.expanded.remove(&key) {
                                this.expanded.insert(key);
                            }
                            cx.notify();
                        })),
                )
                // 一覧から外すスイッチ。消さずに取っておける
                .child(
                    Switch::new(("snippet-enabled", key))
                        .checked(snippet.enabled)
                        .accessibility_label(if label.is_empty() {
                            Msg::SettingsSnippetsEnabledUnnamed.text(lang).to_owned()
                        } else {
                            Msg::SettingsSnippetsEnabled.fmt(lang, &[("name", &label)])
                        })
                        .on_change(cx.listener(move |this, enabled: &bool, _, cx| {
                            if let Some(row) = this.snippets.rows.iter_mut().find(|r| r.key == key)
                            {
                                row.item.enabled = *enabled;
                                this.save_snippets(cx);
                            }
                        })),
                )
                .child(self.row_menu(key, index, count, reorderable, &menu_name, cx));
            let mut item = div()
                .id(("snippet", key))
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .child(crate::reveal::target(("reveal-snippet", key), line));
            if reorderable {
                let target_bg = theme.muted.opacity(0.5);
                item = item
                    .drag_over::<DraggedSnippet>(move |style, _, _, _| style.bg(target_bg))
                    .on_drop(cx.listener(move |this, dragged: &DraggedSnippet, _, cx| {
                        this.drop_snippet(dragged.key, key, cx)
                    }));
            }
            if open && let Some(inputs) = self.snippet_inputs.get(&key) {
                item = item.child(
                    div()
                        .id(("snippet-fields", key))
                        .test_support()
                        .mb_2()
                        .pl_8()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            Input::new(&inputs.name)
                                .small()
                                .aria_label(Msg::SettingsSnippetsName.text(lang)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(text(Msg::SettingsSnippetsBody.text(lang))),
                                )
                                .child(
                                    div().h(px(96.)).child(
                                        Textarea::new(&inputs.body)
                                            .small()
                                            .aria_label(Msg::SettingsSnippetsBody.text(lang)),
                                    ),
                                ),
                        ),
                );
            }
            list = list.child(item);
        }
        let body = row("snippets-row", false, cx)
            .when(shows_filter(count, &query), |this| {
                this.child(list_filter(
                    "snippets-filter",
                    &self.snippet_filter,
                    Msg::SettingsSnippetsFilter.text(lang),
                ))
            })
            .map(|this| {
                if matched.is_some() && shown.is_empty() {
                    this.child(
                        div()
                            .id("snippets-no-match")
                            .test_support()
                            .px_1()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(text(Msg::SettingsFilterNoMatch.text(lang))),
                    )
                } else if !shown.is_empty() {
                    this.child(list)
                } else {
                    this
                }
            })
            .child(
                div().child(crate::reveal::target(
                    "reveal-snippets-add",
                    Button::new("snippets-add")
                        .outline()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .child(text(Msg::SettingsSnippetsAdd.text(lang)))
                        .on_click(cx.listener(|this, _, window, cx| this.add_snippet(window, cx))),
                )),
            );
        div().child(section(None, vec![body.into_any_element()], cx))
    }

    /// 行の「…」メニュー。移動と削除をまとめる。ドラッグだけだとキーボードで並べ替えられないため、移動をここに置く
    fn row_menu(
        &mut self,
        key: RowKey,
        index: usize,
        count: usize,
        reorderable: bool,
        name: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let lang = lang(cx);
        let label = if name.is_empty() {
            Msg::SettingsRowMenuUnnamed.text(lang).to_owned()
        } else {
            Msg::SettingsRowMenu.fmt(lang, &[("name", &name.to_owned())])
        };
        let focus = self
            .menu_focus
            .entry(key)
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let view = cx.entity().downgrade();
        let opened = view.clone();
        Button::new(("snippet-menu", key))
            .ghost()
            .small()
            .icon(Icon::new(IconName::Ellipsis))
            .accessibility_label(label)
            .track_focus(&focus)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                let last = count.saturating_sub(1);
                if reorderable && count > 1 {
                    let moves = [
                        (
                            Msg::SettingsReorderUp,
                            Lucide::ArrowUp,
                            index == 0,
                            index.saturating_sub(1),
                        ),
                        (
                            Msg::SettingsReorderDown,
                            Lucide::ArrowDown,
                            index == last,
                            (index + 1).min(last),
                        ),
                        (
                            Msg::SettingsReorderTop,
                            Lucide::ArrowUpToLine,
                            index == 0,
                            0,
                        ),
                        (
                            Msg::SettingsReorderBottom,
                            Lucide::ArrowDownToLine,
                            index == last,
                            last,
                        ),
                    ];
                    for (label, icon, disabled, to) in moves {
                        let view = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(label.text(lang))
                                .icon(Icon::new(icon))
                                .disabled(disabled)
                                .on_click(move |_, _, cx| {
                                    let _ =
                                        view.update(cx, |this, cx| this.move_snippet(key, to, cx));
                                }),
                        );
                    }
                    menu = menu.separator();
                }
                let view = view.clone();
                menu.item(
                    PopupMenuItem::new(Msg::SettingsRowRemove.text(lang))
                        .icon(Icon::new(Lucide::Trash))
                        .danger()
                        .on_click(move |_, window, cx| {
                            let _ =
                                view.update(cx, |this, cx| this.remove_snippet(key, window, cx));
                        }),
                )
            })
            .on_open_change(move |open, _, cx| {
                let open = *open;
                let _ = opened.update(cx, |this, _| this.menu_open = open);
            })
    }

    pub(crate) fn move_snippet(&mut self, key: RowKey, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.snippets.rows.iter().position(|row| row.key == key) else {
            return;
        };
        if self.snippets.move_row(from, to) {
            self.save_snippets(cx);
        }
    }

    /// 行を消し、見えている並びで同じ位置の行（末尾を消したなら1つ前の行）の「…」へフォーカスを移す。
    /// メニューは閉じると「…」へフォーカスを戻すが、その行ごと消えるので、そのままではキーボードでの操作が途切れるため
    pub(crate) fn remove_snippet(
        &mut self,
        key: RowKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let matched = self.snippet_matched.clone();
        let shown: Vec<RowKey> = shown_rows(&self.snippets.rows, matched.as_ref())
            .into_iter()
            .map(|row| row.key)
            .collect();
        let position = shown.iter().position(|shown| *shown == key);
        let Some(index) = self.snippets.rows.iter().position(|row| row.key == key) else {
            return;
        };
        self.expanded.remove(&key);
        self.snippets.remove(index);
        self.menu_focus.remove(&key);
        self.menu_open = false;
        self.save_snippets(cx);
        self.sync_row_inputs(window, cx);
        let remaining: Vec<RowKey> = shown.into_iter().filter(|shown| *shown != key).collect();
        if let Some(position) = position
            && let Some(next) = remaining.get(position.min(remaining.len().saturating_sub(1)))
            && let Some(focus) = self.menu_focus.get(next)
        {
            self.focus_next = Some(focus.clone());
        }
        cx.notify();
    }

    /// ドラッグで落とした。落とした先の行の位置へ動かす
    pub(crate) fn drop_snippet(&mut self, dragged: RowKey, target: RowKey, cx: &mut Context<Self>) {
        let Some(to) = self.snippets.rows.iter().position(|row| row.key == target) else {
            return;
        };
        self.move_snippet(dragged, to, cx);
        cx.notify();
    }

    /// 書くための空の1件を開き、名前の欄へフォーカスを移す。足した行が絞り込みで隠れないよう、絞り込みを解く
    pub(crate) fn add_snippet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filter = self.snippet_filter.clone();
        self.set_input(&filter, String::new(), window, cx);
        self.snippet_matched = None;
        let (row, saved) = self.snippets.add_blank(new_snippet("", ""));
        // 名前も本文も空の1件は一覧に出ないだけなので、書きかけのまま保存してよい
        if saved {
            self.save_snippets(cx);
        }
        self.expanded.insert(row.key);
        self.sync_row_inputs(window, cx);
        if let Some(inputs) = self.snippet_inputs.get(&row.key) {
            self.focus_next = Some(inputs.name.read(cx).focus_handle(cx));
        }
        cx.notify();
    }
}
