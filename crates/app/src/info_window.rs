//! 使い方と第三者のソフトウェアの窓。どちらも読むだけの窓で、Esc・Cmd+W で閉じる
use std::{collections::HashSet, ops::Range};

use gpui_kit::{
    base::{TestSupportExt as _, TestTextExt as _},
    component::{
        ActiveTheme as _, Icon, IconName,
        button::{Button, ButtonVariants as _},
        scroll::ScrollableElement as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    draft_keys::Platform,
    i18n::Lang,
    messages::Msg,
    ui::{
        keys::{has_no_modifiers, is_close_window_key, is_quit_key},
        manual::{github_slug, is_key_combo, key_combo_keys, select_platform},
    },
};
use serde::Deserialize;

use crate::{
    reveal,
    settings_window::{problem_alert, prose, selectable, selectable_part},
    windows::close_info,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InfoKind {
    Manual,
    Licenses,
}

/// 使い方の見出しの役割。
/// FIX: accesskit_macos は `Heading` を macOS に無い役割名で出し、VoiceOver が見出しとして扱わない。
/// `AXHeading` になる役割で出す
pub(crate) const HEADING: Role = if cfg!(target_os = "macos") {
    Role::DocSubtitle
} else {
    Role::Heading
};

/// 見出しが本文の区画の上端からこの距離に入ったら、その節を読んでいるとみなす
const READING_OFFSET: Pixels = px(24.);

// --- マニュアル -----------------------------------------------------------------------------

/// 文の中の一続きの文字と、その飾り
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// キーキャップで出すキー（`Cmd+Enter` の Cmd と Enter）
    pub key: bool,
    /// リンク先。本文の節（`#section-2` の番号）か、外のページ
    pub link: Option<Link>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Link {
    Section(usize),
    Url(String),
}

#[derive(Clone, Debug)]
pub(crate) enum Block {
    /// 見出し2（節）。番号は目次の順
    Section {
        index: usize,
        title: String,
    },
    Heading(Vec<Run>),
    Paragraph(Vec<Run>),
    List {
        ordered: bool,
        start: u32,
        items: Vec<Vec<Block>>,
    },
    Table {
        head: Vec<Vec<Run>>,
        rows: Vec<Vec<Vec<Run>>>,
    },
    Code(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Manual {
    pub title: String,
    pub sections: Vec<String>,
    pub blocks: Vec<Block>,
}

fn manual_source(lang: Lang) -> &'static str {
    match lang {
        Lang::Ja => include_str!("../../../docs/manual/ja.md"),
        Lang::En => include_str!("../../../docs/manual/en.md"),
    }
}

/// 同梱のマニュアルから、開いた OS の分だけを読む
pub(crate) fn manual(lang: Lang, platform: Platform) -> Manual {
    let source =
        select_platform(manual_source(lang), platform).expect("the bundled manual is valid");
    parse_manual(&source)
}

pub(crate) fn parse_manual(source: &str) -> Manual {
    let root = markdown::to_mdast(source, &markdown::ParseOptions::gfm())
        .expect("markdown without MDX always parses");
    let children = root.children().cloned().unwrap_or_default();
    // リンクは後ろの節を指すこともあるので、描く前に見出し2を集めておく
    let slugs: Vec<String> = children
        .iter()
        .filter_map(|node| match node {
            markdown::mdast::Node::Heading(heading) if heading.depth == 2 => {
                Some(github_slug(&node.to_string()))
            }
            _ => None,
        })
        .collect();
    let mut manual = Manual {
        title: String::new(),
        sections: Vec::new(),
        blocks: Vec::new(),
    };
    for node in &children {
        if let markdown::mdast::Node::Heading(heading) = node {
            match heading.depth {
                1 => {
                    manual.title = node.to_string();
                    continue;
                }
                2 => {
                    let title = node.to_string();
                    manual.blocks.push(Block::Section {
                        index: manual.sections.len(),
                        title: title.clone(),
                    });
                    manual.sections.push(title);
                    continue;
                }
                _ => {}
            }
        }
        if let Some(block) = block(node, &slugs) {
            manual.blocks.push(block);
        }
    }
    manual
}

fn block(node: &markdown::mdast::Node, slugs: &[String]) -> Option<Block> {
    use markdown::mdast::Node;
    match node {
        Node::Heading(heading) => Some(Block::Heading(runs(&heading.children, slugs))),
        Node::Paragraph(paragraph) => Some(Block::Paragraph(runs(&paragraph.children, slugs))),
        Node::List(list) => Some(Block::List {
            ordered: list.ordered,
            start: list.start.unwrap_or(1),
            items: list
                .children
                .iter()
                .map(|item| {
                    item.children()
                        .map(|children| children.iter().filter_map(|n| block(n, slugs)).collect())
                        .unwrap_or_default()
                })
                .collect(),
        }),
        Node::Table(table) => {
            let mut rows = table.children.iter().map(|row| {
                row.children()
                    .map(|cells| {
                        cells
                            .iter()
                            .map(|cell| {
                                runs(cell.children().map(Vec::as_slice).unwrap_or(&[]), slugs)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            });
            let head = rows.next().unwrap_or_default();
            Some(Block::Table {
                head,
                rows: rows.collect(),
            })
        }
        Node::Code(code) => Some(Block::Code(code.value.clone())),
        _ => None,
    }
}

fn runs(nodes: &[markdown::mdast::Node], slugs: &[String]) -> Vec<Run> {
    let mut out = Vec::new();
    push_runs(nodes, &Run::default(), slugs, &mut out);
    collapse_cjk_line_breaks(out)
}

fn push_runs(nodes: &[markdown::mdast::Node], style: &Run, slugs: &[String], out: &mut Vec<Run>) {
    use markdown::mdast::Node;
    for node in nodes {
        match node {
            Node::Text(text) => out.push(Run {
                text: text.value.clone(),
                ..style.clone()
            }),
            Node::Break(_) => out.push(Run {
                text: "\n".into(),
                ..style.clone()
            }),
            Node::Strong(strong) => push_runs(
                &strong.children,
                &Run {
                    bold: true,
                    ..style.clone()
                },
                slugs,
                out,
            ),
            Node::Emphasis(emphasis) => push_runs(
                &emphasis.children,
                &Run {
                    italic: true,
                    ..style.clone()
                },
                slugs,
                out,
            ),
            Node::Link(link) => {
                let target = match link.url.strip_prefix('#') {
                    Some(slug) => slugs
                        .iter()
                        .position(|s| *s == github_slug(slug))
                        .map(Link::Section),
                    None if link.url.starts_with("https://") => Some(Link::Url(link.url.clone())),
                    None => None,
                };
                push_runs(
                    &link.children,
                    &Run {
                        link: target,
                        ..style.clone()
                    },
                    slugs,
                    out,
                )
            }
            Node::InlineCode(code) if is_key_combo(&code.value) => {
                // キーの組み合わせは、キーごとのキーキャップにする。+ は見た目では並べて示すので出さない
                for (index, combo) in key_combo_keys(&code.value).into_iter().enumerate() {
                    if index > 0 {
                        out.push(Run {
                            text: " / ".into(),
                            ..style.clone()
                        });
                    }
                    for (index, key) in combo.into_iter().enumerate() {
                        if index > 0 {
                            out.push(Run {
                                text: "\u{2009}".into(),
                                ..style.clone()
                            });
                        }
                        out.push(Run {
                            text: format!("\u{2006}{key}\u{2006}"),
                            key: true,
                            ..style.clone()
                        });
                    }
                }
            }
            Node::InlineCode(code) => out.push(Run {
                text: code.value.clone(),
                code: true,
                ..style.clone()
            }),
            other => {
                if let Some(children) = other.children() {
                    push_runs(children, style, slugs, out);
                }
            }
        }
    }
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
}

fn is_terminator(c: char) -> bool {
    matches!(c, '。' | '、' | '！' | '？' | '」' | '』' | '）')
}

/// 日本語の行送りが空白になって出るのを防ぐ。
/// 詰めるのは、約物の直後の改行と、両側が日本語の文字の改行。ほかの改行は空白にする
pub(crate) fn collapse_cjk_line_breaks(runs: Vec<Run>) -> Vec<Run> {
    let chars: Vec<char> = runs.iter().flat_map(|run| run.text.chars()).collect();
    let mut position = 0usize;
    runs.into_iter()
        .map(|mut run| {
            let mut text = String::with_capacity(run.text.len());
            for c in run.text.chars() {
                if c == '\n' {
                    let before = position.checked_sub(1).map(|i| chars[i]);
                    let after = chars.get(position + 1).copied();
                    let join = before.is_some_and(is_terminator)
                        || (before.is_some_and(is_cjk) && after.is_some_and(is_cjk));
                    if !join {
                        text.push(' ');
                    }
                } else {
                    text.push(c);
                }
                position += 1;
            }
            run.text = text;
            run
        })
        .filter(|run| !run.text.is_empty())
        .collect()
}

pub(crate) fn plain(runs: &[Run]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

// --- 第三者のソフトウェア ---------------------------------------------------------------------

/// 第三者のソフトウェアの一覧（`scripts/license-display.mjs` が作る形）。ビルドのときに埋め込む
const LICENSE_DATA: &str = include_str!(concat!(env!("OUT_DIR"), "/third-party-licenses.json"));

#[derive(Deserialize, Clone, Debug)]
pub(crate) struct LicenseText {
    pub name: String,
    pub text: String,
}

#[derive(Deserialize, Clone, Debug)]
pub(crate) struct LicensePackage {
    pub name: String,
    pub versions: Vec<String>,
    pub license: String,
    pub repository: Option<String>,
    pub texts: Vec<usize>,
}

#[derive(Deserialize, Clone, Debug)]
pub(crate) struct LicenseList {
    pub texts: Vec<LicenseText>,
    pub packages: Vec<LicensePackage>,
}

/// 一覧を読む。無い・読めないときは `None`（窓は読めないと出す）
pub(crate) fn parse_licenses(data: &str) -> Option<LicenseList> {
    if data.trim().is_empty() {
        return None;
    }
    serde_json::from_str(data)
        .inspect_err(|error| log::warn!("couldn't read the license list: {error}"))
        .ok()
}

/// テストで差し替える一覧
#[derive(Default)]
pub(crate) struct LicenseData(pub Option<String>);
impl Global for LicenseData {}

// --- 窓 ----------------------------------------------------------------------------------------

/// 上下のキーで送る幅。本文の1行と少し
const KEY_SCROLL_STEP: Pixels = px(40.);

pub struct InfoView {
    kind: InfoKind,
    lang: Lang,
    focus: FocusHandle,
    scroll: ScrollHandle,
    toc_scroll: ScrollHandle,
    manual: Option<std::rc::Rc<Manual>>,
    /// 目次で塗る、読んでいる節
    current: usize,
    /// 目次から節へ移った後のスクロールの位置。最後の方の短い節は見出しが上端まで来ないので、
    /// スクロールの位置から決めると押した節と違う節が塗られる。位置が動くまでは、押した節を塗る
    jumped: Option<Option<Pixels>>,
    licenses: Option<LicenseList>,
    /// 開いている行。本文は数百件あり長いので、開いた行の分だけ描く
    opened: HashSet<usize>,
    /// ソースの置き場所を開けなかったか。押しても何も起きないと、押せていないのと見分けが付かないため
    open_failed: bool,
    _subscriptions: Vec<Subscription>,
}

impl InfoView {
    pub fn new(kind: InfoKind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lang = crate::settings::lang(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        crate::theme::apply(window, cx);
        let keys = crate::keys::intercept(window, cx, Self::key_down);
        let licenses = match kind {
            InfoKind::Manual => None,
            InfoKind::Licenses => {
                let data = cx
                    .try_global::<LicenseData>()
                    .and_then(|data| data.0.clone())
                    .unwrap_or_else(|| LICENSE_DATA.to_owned());
                parse_licenses(&data)
            }
        };
        Self {
            kind,
            lang,
            focus,
            scroll: ScrollHandle::new(),
            toc_scroll: ScrollHandle::new(),
            manual: (kind == InfoKind::Manual)
                .then(|| std::rc::Rc::new(manual(lang, Platform::current()))),
            current: 0,
            jumped: None,
            licenses,
            opened: HashSet::new(),
            open_failed: false,
            _subscriptions: vec![keys],
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = crate::keys::pressed(event, false, window);
        if is_quit_key(&key, Platform::current()) {
            cx.stop_propagation();
            cx.defer(crate::windows::quit);
            return;
        }
        if has_no_modifiers(&key) && self.scroll_by_key(&key.key, cx) {
            cx.stop_propagation();
            return;
        }
        if is_close_window_key(&key, Platform::current()) {
            cx.stop_propagation();
            // この窓を更新している最中なので、受け口から戻ってから閉じる
            let kind = self.kind;
            cx.defer(move |cx| close_info(kind, cx));
        }
    }

    /// 本文を送るキーなら、送って true を返す
    fn scroll_by_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        // 1画面ずつ送るときは、読んでいた行を見失わないよう少し重ねる
        let page = self.scroll.bounds().size.height * 0.9;
        let end = self.scroll.max_offset().y;
        let mut offset = self.scroll.offset();
        offset.y = match key {
            "ArrowDown" => offset.y - KEY_SCROLL_STEP,
            "ArrowUp" => offset.y + KEY_SCROLL_STEP,
            "PageDown" => offset.y - page,
            "PageUp" => offset.y + page,
            "Home" => px(0.),
            "End" => -end,
            _ => return false,
        }
        .clamp(-end, px(0.));
        self.scroll.set_offset(offset);
        cx.notify();
        true
    }

    /// 目次から節へ移る。スクロールするのはページではなく本文の区画なので、見出しまで送る
    pub(crate) fn jump(&mut self, section: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manual) = &self.manual else {
            return;
        };
        let Some(item) = manual
            .blocks
            .iter()
            .position(|block| matches!(block, Block::Section { index, .. } if *index == section))
        else {
            return;
        };
        self.current = section;
        self.jumped = Some(None);
        self.scroll.scroll_to_top_of_item(item);
        let view = cx.entity().downgrade();
        // 送った位置は次に描いたときに決まるので、その後で覚える
        window.on_next_frame(move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                if this.jumped == Some(None) {
                    this.jumped = Some(Some(this.scroll.offset().y));
                }
                cx.notify();
            });
        });
        cx.notify();
    }

    /// スクロールの位置から、読んでいる節を決める
    fn reading(&mut self) -> usize {
        let Some(manual) = &self.manual else {
            return 0;
        };
        if let Some(jumped) = self.jumped {
            match jumped {
                Some(offset) if (self.scroll.offset().y - offset).abs() >= px(1.) => {
                    self.jumped = None
                }
                _ => return self.current,
            }
        }
        // FIX: gpui-fast の bounds_for_item は、スクロールしても描き直すまで前の位置のままのことがある（実機の Linux で、
        // 送った後も先頭の節のままだった）。先頭の項目からの距離にして、スクロールの量と比べる
        let read_line = -self.scroll.offset().y + READING_OFFSET;
        let first = self.scroll.bounds_for_item(0).map(|bounds| bounds.top());
        let mut reading = 0;
        for (item, block) in manual.blocks.iter().enumerate() {
            if let Block::Section { index, .. } = block
                && let (Some(first), Some(bounds)) = (first, self.scroll.bounds_for_item(item))
                && bounds.top() - first <= read_line
            {
                reading = *index;
            }
        }
        // 末尾まで送ったら、上端まで来られない最後の節を読んでいる
        let max = self.scroll.max_offset().y;
        if max > px(0.) && -self.scroll.offset().y >= max - px(1.) {
            reading = manual.sections.len().saturating_sub(1);
        }
        self.current = reading;
        reading
    }

    fn open_url(&mut self, url: &str, cx: &mut Context<Self>) {
        self.open_failed = false;
        if let Err(error) = cx.global_mut::<crate::hooks::Hooks>().0.open_url(url) {
            log::warn!("couldn't open {url}: {error}");
            self.open_failed = true;
        }
        cx.notify();
    }

    fn render_manual(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let lang = crate::settings::lang(cx);
        if self.lang != lang {
            // 開いたまま設定で言語を変えたときも追う
            self.lang = lang;
            self.manual = Some(std::rc::Rc::new(manual(lang, Platform::current())));
        }
        let reading = self.reading();
        let Some(manual) = self.manual.clone() else {
            return div().into_any_element();
        };
        let theme = cx.theme().clone();
        // 目次は設定の窓のサイドバーと同じ幅と色にする
        let mut toc = div()
            .id("manual-toc")
            .test_support()
            .role(Role::Group)
            .aria_label(Msg::ManualContents.text(lang))
            .w(px(192.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .p_2()
            .overflow_y_scroll()
            .track_scroll(&self.toc_scroll)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .bg(theme.sidebar)
            .child(
                div()
                    .px_2()
                    .pt_1()
                    .pb_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(prose(manual.title.clone())),
            );
        for (index, title) in manual.sections.iter().enumerate() {
            let current = index == reading;
            toc =
                toc.child(reveal::target(
                    ("reveal-toc", index),
                    // 読んでいる節の印は外側の行に持たせ、押す所は Tab で移れて Enter・Space で押せるボタンにする
                    div()
                        .id(("manual-toc-item", index))
                        .test_support()
                        .when(current, |this| this.aria_selected(true))
                        .child(
                            Button::new(("manual-toc-link", index))
                                .ghost()
                                .accessibility_label(title.clone())
                                .w_full()
                                .h_auto()
                                .px_2()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .when(current, |this| {
                                    this.bg(theme.sidebar_accent)
                                        .text_color(theme.sidebar_accent_foreground)
                                        .font_weight(FontWeight::MEDIUM)
                                })
                                // ボタンは中身を1行で中央に寄せるので、行いっぱいの箱で左に寄せ、長い名前は折り返す
                                .child(
                                    div()
                                        .w_full()
                                        .whitespace_normal()
                                        .child(title.clone())
                                        .test_text(title.clone()),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.jump(index, window, cx)
                                })),
                        ),
                ));
        }
        let mut body = div()
            .id("manual-body")
            .test_support()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px_8()
            .pt_2()
            .pb_12()
            .on_scroll(cx.listener(|_, _, _, cx| cx.notify()));
        for (index, block) in manual.blocks.iter().enumerate() {
            body = body.child(self.render_block(block, &format!("b{index}"), true, cx));
        }
        div()
            .flex()
            .size_full()
            .child(reveal::container(&self.toc_scroll, toc))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(body)
                    .vertical_scrollbar(&self.scroll),
            )
            .into_any_element()
    }

    fn render_block(
        &self,
        block: &Block,
        id: &str,
        top: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        // 本文はデジタル庁デザインシステムの読み物の本文（16px・行高 1.75）に合わせる
        match block {
            Block::Section { index, title } => div()
                .id(("manual-section", *index))
                .role(HEADING)
                .aria_level(2)
                .aria_label(title.clone())
                .test_support()
                .when(*index > 0, |this| this.mt_10())
                .when(*index == 0, |this| this.mt_4())
                // 見出しの大きさは gpui-kit の TextView の比（text/compat.rs。h2 は 1.5rem、h3 は 1.25rem）にする
                .text_2xl()
                .font_weight(FontWeight::BOLD)
                .child(title.clone())
                .test_text(title.clone())
                .into_any_element(),
            Block::Heading(runs) => div()
                .id(SharedString::from(format!("manual-heading-{id}")))
                .role(HEADING)
                .aria_level(3)
                .aria_label(plain(runs))
                .mt_6()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(self.rich_text(runs, id, cx))
                .into_any_element(),
            Block::Paragraph(runs) => div()
                .when(top, |this| this.mt_3())
                .text_base()
                .line_height(relative(1.75))
                .child(self.rich_text(runs, id, cx))
                .into_any_element(),
            Block::List {
                ordered,
                start,
                items,
            } => {
                let mut list = div().mt_3().flex().flex_col().gap_1();
                for (index, item) in items.iter().enumerate() {
                    let marker = if *ordered {
                        // 手順の番号は、丸の中の数字にして本文から離す。
                        // ADR: 丸は本文の1行目（16px・行の高さ 1.75 で 28px）の中ほどに来る大きさと位置にする。ライブラリの文書表示（TextView）に丸の番号は無く、揃える既定が無い
                        div()
                            .flex_none()
                            .mt(px(4.))
                            .size(px(22.))
                            .rounded_full()
                            .bg(theme.primary)
                            .text_color(theme.primary_foreground)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child((*start as usize + index).to_string())
                    } else {
                        div()
                            .flex_none()
                            .w(px(20.))
                            .text_color(theme.muted_foreground)
                            .child("•")
                    };
                    let mut content = div().flex_1().min_w_0().flex().flex_col().gap_1();
                    for (child_index, child) in item.iter().enumerate() {
                        content = content.child(self.render_block(
                            child,
                            &format!("{id}-{index}-{child_index}"),
                            false,
                            cx,
                        ));
                    }
                    list = list.child(
                        div()
                            .flex()
                            .gap_2()
                            .text_base()
                            .line_height(relative(1.75))
                            .when(*ordered, |this| this.gap_2p5())
                            .child(marker)
                            .child(content),
                    );
                }
                list.into_any_element()
            }
            Block::Table { head, rows } => {
                let columns = head.len().max(1);
                let mut cell = |runs: &Vec<Run>, cell_id: String, header: bool| {
                    div()
                        .px_3()
                        .py_2()
                        .border_b_1()
                        .border_color(theme.border)
                        .when(header, |this| {
                            this.font_weight(FontWeight::SEMIBOLD).bg(theme.muted)
                        })
                        .child(self.rich_text(runs, &cell_id, cx))
                };
                let mut grid = div()
                    .id(SharedString::from(format!("manual-table-{id}")))
                    .test_support()
                    .role(Role::Group)
                    .aria_label(Msg::ManualTable.text(self.lang))
                    .mt_3()
                    .grid()
                    .grid_cols(columns as u16)
                    .border_1()
                    .border_color(theme.border)
                    .rounded_md()
                    .text_sm();
                for (index, runs) in head.iter().enumerate() {
                    grid = grid.child(cell(runs, format!("{id}-h{index}"), true));
                }
                for (row_index, row) in rows.iter().enumerate() {
                    for (index, runs) in row.iter().enumerate() {
                        grid = grid.child(cell(runs, format!("{id}-{row_index}-{index}"), false));
                    }
                }
                grid.into_any_element()
            }
            Block::Code(code) => div()
                .mt_3()
                .p_3()
                .rounded_md()
                .bg(theme.muted)
                .font_family(theme.mono_font_family.clone())
                .text_sm()
                .child(selectable(
                    SharedString::from(format!("manual-code-{id}")),
                    code.clone(),
                    Vec::new(),
                ))
                .into_any_element(),
        }
    }

    /// 文の中の飾り（太字・コード・キーキャップ・リンク）を、1つの文として描く。日本語の折り返しを、飾りの境目で切らないため
    fn rich_text(&self, runs: &[Run], id: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let text = plain(runs);
        let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
        let mut links: Vec<(Range<usize>, Link)> = Vec::new();
        let mut start = 0;
        for run in runs {
            let range = start..start + run.text.len();
            start = range.end;
            let mut style = HighlightStyle::default();
            if run.bold {
                style.font_weight = Some(FontWeight::BOLD);
            }
            if run.italic {
                style.font_style = Some(FontStyle::Italic);
            }
            if run.code || run.key {
                style.background_color = Some(theme.muted);
            }
            if run.key {
                style.font_weight = Some(FontWeight::MEDIUM);
            }
            if let Some(link) = &run.link {
                style.color = Some(theme.primary);
                style.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(theme.primary),
                    wavy: false,
                });
                links.push((range.clone(), link.clone()));
            }
            if style != HighlightStyle::default() {
                highlights.push((range, style));
            }
        }
        let text_id = SharedString::from(format!("manual-text-{id}"));
        if links.is_empty() {
            return selectable(text_id, text, highlights).into_any_element();
        }
        // 読み上げには、重ねるほうが同じ文を渡す
        let selectable = selectable_part(text_id, text.clone().into(), highlights.clone());
        // ADR: 選べる文の部品はリンクを押せず、リンクを押せる部品は文を選べない。同じ組みの見えない文を重ね、押すのはそちらで受ける。
        // 字の太さと傾きだけを揃え、色と下線は付けない
        let shapes: Vec<_> = highlights
            .into_iter()
            .map(|(range, style)| {
                let shape = HighlightStyle {
                    font_weight: style.font_weight,
                    font_style: style.font_style,
                    ..HighlightStyle::default()
                };
                (range, shape)
            })
            .filter(|(_, shape)| *shape != HighlightStyle::default())
            .collect();
        let styled = StyledText::new(text).with_highlights(shapes);
        let ranges: Vec<Range<usize>> = links.iter().map(|(range, _)| range.clone()).collect();
        let targets: Vec<Link> = links.into_iter().map(|(_, link)| link).collect();
        let view = cx.entity().downgrade();
        let links = InteractiveText::new(SharedString::from(format!("manual-links-{id}")), styled)
            .on_click(ranges, move |index, window, cx| {
                let target = targets[index].clone();
                let _ = view.update(cx, |this, cx| match target {
                    Link::Section(section) => this.jump(section, window, cx),
                    Link::Url(url) => this.open_url(&url, cx),
                });
            });
        div()
            .relative()
            .child(selectable)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .text_color(transparent_black())
                    .child(links),
            )
            .into_any_element()
    }

    fn render_licenses(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let lang = crate::settings::lang(cx);
        let theme = cx.theme().clone();
        let mut content = div()
            .id("licenses-scroll")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px_6()
            .py_6()
            .child(
                // 題は、使い方の節の見出しと同じ大きさ（TextView の h2）にする
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(prose(Msg::LicensesTitle.text(lang))),
            )
            .when(self.open_failed, |this| {
                this.child(div().mt_2().child(problem_alert(
                    "licenses-open-failed",
                    Msg::LicensesOpenFailed.text(lang),
                )))
            });
        let Some(list) = self.licenses.clone() else {
            return content
                .child(
                    div()
                        .id("licenses-unavailable")
                        .test_support()
                        .mt_4()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(prose(Msg::LicensesUnavailable.text(lang))),
                )
                .into_any_element();
        };
        let mut rows = div()
            .id("licenses")
            .test_support()
            .mt_4()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme.border);
        let count = list.packages.len();
        for (index, package) in list.packages.iter().enumerate() {
            let opened = self.opened.contains(&index);
            let summary = format!(
                "{} {} {}",
                package.name,
                package.versions.join(", "),
                package.license
            );
            let mut row = div()
                .id(("license", index))
                .test_support()
                .flex()
                .flex_col()
                .when(index + 1 < count, |this| {
                    this.border_b_1().border_color(theme.border)
                })
                .child(reveal::target(
                    ("reveal-license", index),
                    // 開閉は Tab で移れて Enter・Space で押せるボタンにする
                    Button::new(("license-toggle", index))
                        .ghost()
                        .accessibility_label(summary.clone())
                        .aria_expanded(opened)
                        .w_full()
                        .h_auto()
                        .px_3()
                        .py_2()
                        .rounded_none()
                        .text_sm()
                        .font_weight(FontWeight::NORMAL)
                        // ボタンは中身を1行で中央に寄せるので、行いっぱいの箱で左に寄せ、長い式は折り返す
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap_2()
                                .whitespace_normal()
                                .child(
                                    Icon::new(if opened {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .size_4()
                                    .flex_none(),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(package.name.clone())
                                        .test_text(package.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_color(theme.muted_foreground)
                                        .child(package.versions.join(", ")),
                                )
                                // 長い式（rustix の「Apache-2.0 WITH LLVM-exception OR …」）は語の間で折る
                                .child(
                                    div()
                                        .ml_auto()
                                        .max_w(relative(0.6))
                                        .pl_4()
                                        .text_right()
                                        .text_color(theme.muted_foreground)
                                        .child(package.license.clone())
                                        .test_text(package.license.clone()),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.opened.remove(&index) {
                                this.opened.insert(index);
                            }
                            cx.notify();
                        })),
                ));
            if opened {
                let mut details = div().flex().flex_col().gap_3().p_3();
                // ソースの置き場所を出す。MPL-2.0 のパッケージが入っており、受け取る人にソースの入手先を知らせる必要があるため
                if let Some(url) = package
                    .repository
                    .clone()
                    .filter(|url| url.starts_with("https://"))
                {
                    // 見出しの語は文として置き、置き場所の URL だけをリンクにする。
                    // Tab で移れて Enter で開けるよう、ボタンのリンクの形にする
                    details = details.child(
                        div()
                            .flex()
                            .flex_wrap()
                            // FIX: 揃えを baseline にすると、リンクのボタンの基準の線が文字の線とずれ、「ソース:」が上に出る。
                            // 同じ大きさの文字の行の高さを揃えて中央で並べる
                            .items_center()
                            .gap_1()
                            .text_sm()
                            .child(
                                div()
                                    .line_height(relative(1.25))
                                    .child(prose(format!("{}:", Msg::LicensesSource.text(lang)))),
                            )
                            .child(
                                Button::new(("license-source", index))
                                    .link()
                                    .accessibility_label(url.clone())
                                    .h_auto()
                                    .min_w_0()
                                    .text_sm()
                                    .underline()
                                    .line_height(relative(1.25))
                                    .child(div().child(url.clone()).test_text(url.clone()))
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| this.open_url(&url, cx)),
                                    ),
                            ),
                    );
                }
                for &text_index in &package.texts {
                    // 1つのパッケージに条文がいくつもあるので、選ぶ範囲を分けて持てるよう、条文ごとの ID にする
                    let text_id = SharedString::from(format!("license-text-{text_index}"));
                    let Some(license) = list.texts.get(text_index) else {
                        continue;
                    };
                    details = details.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child(prose(license.name.clone())),
                            )
                            .child(
                                div()
                                    .rounded_md()
                                    .bg(theme.muted)
                                    .px_3()
                                    .py_2()
                                    .text_xs()
                                    .line_height(relative(1.625))
                                    .child(selectable(text_id, license.text.clone(), Vec::new())),
                            ),
                    );
                }
                row = row.child(details);
            }
            rows = rows.child(row);
        }
        content = content.child(rows);
        div()
            .relative()
            .size_full()
            .child(reveal::container(&self.scroll, content))
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }
}

impl Render for InfoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let content = match self.kind {
            InfoKind::Manual => self.render_manual(cx),
            InfoKind::Licenses => self.render_licenses(cx),
        };
        let content = div()
            .track_focus(&self.focus)
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(content);
        let kind = self.kind;
        let lang = crate::settings::lang(cx);
        let title = crate::windows::info_title(kind, lang);
        crate::title_bar::wrap(
            content.into_any_element(),
            title,
            window,
            move |window, cx| crate::windows::close_info_requested(kind, window, cx),
            None,
        )
    }
}
