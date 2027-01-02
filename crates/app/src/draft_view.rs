//! テキストウィンドウの画面。
//! 窓は隠すたびに作り直すので、窓より長く生きる状態は draft.rs の DraftState に持つ。
use std::{ops::Range, time::Duration};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{
    base::{TestSupportExt as _, TestTextExt as _},
    component::{
        ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _,
        alert::Alert,
        button::{Button, ButtonVariants as _},
        input::{InputEvent, Textarea, TextareaState},
        kbd::Kbd,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    config::{DEFAULT_DRAFT_FONT_SIZE, MAX_DRAFT_FONT_SIZE, MIN_DRAFT_FONT_SIZE},
    draft_file,
    draft_keys::{DraftAction, Platform},
    i18n::Lang,
    messages::Msg,
    text::{self, Replacement},
    ui::{
        color::{GUIDANCE_COLOR_DARK, GUIDANCE_COLOR_LIGHT},
        errors::{draft_file_problem, settings_save_problem},
        font::{FontFamily, FontSizeChange, GenericFamily, font_families, next_font_size},
        history::{HistoryDirection, history_direction},
        keys::{
            draft_action_for, font_size_key_for, font_size_key_label, format_keys, is_dismiss_key,
            is_tab_key, key_hint,
        },
        snippets::new_snippet,
    },
};

use crate::{
    draft::{self, DraftState},
    palette::{Palette, PaletteEvent, PaletteKind, Picked, RegisterTarget},
    settings::{self, Settings, lang},
};

/// 文字の大きさのボタンを、マウスを止めてから消すまで
const FONT_BUTTONS_MS: u64 = 2000;
/// 「定型文」のボタンをアイコンだけにする窓の幅
const NARROW_WIDTH: f32 = 497.;
/// 入力欄の文字の行の高さ（文字の大きさに対する比）
const LINE_HEIGHT: f32 = 1.5;
/// 入力欄の枠の内側の余白。gpui-kit の入力欄（Medium）の余白に枠の 1px を足した値で、案内を入力欄の文字の位置に重ねるのに使う
const INPUT_PADDING_X: f32 = 11.;
const INPUT_PADDING_Y: f32 = 9.;

/// 置き換え辞書で書き換わる範囲（入力欄の UTF-8 の位置）と、置き換えた後の文字列
#[derive(Clone, PartialEq)]
struct Highlight {
    range: Range<usize>,
    to: String,
}

/// マウスを乗せたハイライトと、ツールチップを出す位置
struct Hovered {
    to: String,
    x: Pixels,
    top: Pixels,
    bottom: Pixels,
}

pub struct DraftView {
    input: Entity<TextareaState>,
    palette: Option<Entity<Palette>>,
    /// 一覧を出したときの入力欄の選択範囲。差し込む先・登録する範囲で、閉じたときにも戻す
    selection_before: Range<usize>,
    font_buttons: bool,
    font_buttons_hovered: bool,
    font_buttons_until: Option<std::time::Instant>,
    font_buttons_timer: bool,
    highlights: Vec<Highlight>,
    highlights_key: Option<(String, Vec<Replacement>, bool)>,
    hovered: Option<Hovered>,
    /// 右上のメニューを開いているか。開いている間のキーは、メニューが受ける
    menu_open: bool,
    _subscriptions: Vec<Subscription>,
    /// 出している一覧の知らせの受け口。一覧を出すたびに入れ替える
    _palette_subscription: Option<Subscription>,
}

impl DraftView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::theme::apply(window, cx);
        let input = draft::prepare_input(window, cx);
        input.update(cx, |input, cx| input.focus(window, cx));
        let activation = cx.observe_window_activation(window, |_, window, cx| {
            draft::activation_changed(window, cx)
        });
        let appearance =
            cx.observe_window_appearance(window, |_, window, cx| crate::theme::apply(window, cx));
        // ADR: キーは、入力欄や一覧の欄に割り当てた操作（上下キーでの移動・Tab・Enter・Esc など）より先に受ける。
        // GPUI は割り当てた操作を key_down の受け口より先に呼び、そこで止まるため
        let keys = crate::keys::intercept(window, cx, Self::key_down);
        // 出した履歴を書き換えたら、そこで履歴をたどるのをやめる。入力欄の中身をこちらで替える set_value は知らせを出さない
        let change = cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.global_mut::<DraftState>().history.stop_browsing();
                this.hovered = None;
                cx.notify();
            }
        });
        Self {
            input,
            palette: None,
            selection_before: 0..0,
            font_buttons: false,
            font_buttons_hovered: false,
            font_buttons_until: None,
            font_buttons_timer: false,
            highlights: Vec::new(),
            highlights_key: None,
            hovered: None,
            menu_open: false,
            _subscriptions: vec![activation, appearance, change, keys],
            _palette_subscription: None,
        }
    }

    fn value(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// 入力欄にフォーカスを移す。欄の側の `focus` を通さないと、カーソルが点滅を始めない
    fn focus_input(&self, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn composing(&self, cx: &App) -> bool {
        self.input.read(cx).is_composing()
            || self
                .palette
                .as_ref()
                .is_some_and(|palette| palette.read(cx).is_composing(cx))
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_font_buttons(cx);
        let key_event = event;
        let event = crate::keys::pressed(event, self.composing(cx), window);
        // メニューを開いている間の Esc は、メニューを閉じるのに使う（窓は隠さない）。ほかのキーもメニューに任せる
        if self.menu_open {
            // メニューは Tab を受けない。流すと、メニューを出したままフォーカスだけが入力欄へ移り、Esc で閉じられなくなる
            if key_event.keystroke.key == "tab" {
                cx.stop_propagation();
            }
            return;
        }
        let platform = Platform::current();
        // 文字の大きさのキーは変えられないキーなので、割り当てた操作より先に受ける。一覧を出していても効かせる
        if let Some(change) = font_size_key_for(&event, platform) {
            cx.stop_propagation();
            self.change_font_size(change, cx);
            return;
        }
        let action = draft_action_for(
            &event,
            &cx.global::<Settings>().config.text_window_keys,
            platform,
        );
        if let Some(palette) = &self.palette {
            // 一覧を開いたキーで閉じる。設定のキーは、定型文がないときの案内に出すので、一覧を閉じてから効かせる
            // （設定で足した定型文は、開いたままの一覧には出ないため）。
            // ほかのテキストウィンドウのキーは何もしない（一覧の中のキーは一覧が受ける）
            let toggle = match palette.read(cx).kind() {
                PaletteKind::Snippets => DraftAction::Snippets,
                PaletteKind::History => DraftAction::HistorySearch,
            };
            if action == Some(toggle) {
                cx.stop_propagation();
                self.close_palette(window, cx);
            } else if action == Some(DraftAction::Settings) {
                cx.stop_propagation();
                self.close_palette(window, cx);
                self.run_action(DraftAction::Settings, window, cx);
            } else if action.is_some() {
                cx.stop_propagation();
            } else {
                palette.update(cx, |palette, cx| palette.key_down(key_event, window, cx));
            }
            return;
        }
        if is_dismiss_key(&event) {
            cx.stop_propagation();
            log::info!("dismiss");
            draft::hide(false, true, self.input.clone(), window, cx);
            return;
        }
        // 今は使えない操作のキーも、何もせずに止める
        if let Some(action) = action {
            cx.stop_propagation();
            self.run_action(action, window, cx);
            return;
        }
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        // Tab は入力欄の中でタブ文字にする。既定のままだと入力欄の外へフォーカスが移り、ボタンは Tab の順から外してあるので打てなくなる
        if is_tab_key(&event) && focused {
            cx.stop_propagation();
            self.input
                .update(cx, |input, cx| input.replace("\t", window, cx));
            return;
        }
        if focused && let Some(direction) = history_direction(&event) {
            self.recall_history(direction, window, cx);
        }
    }

    /// キーに割り当てた操作を呼ぶ。今は使えない操作なら何もしない
    pub(crate) fn run_action(
        &mut self,
        action: DraftAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            DraftAction::Copy => draft::hide(true, true, self.input.clone(), window, cx),
            // 設定のキーは開閉する。開いていれば、見えているかに関わらず閉じる（メニューの「設定...」は開くだけ）。
            // テキストウィンドウを更新している最中なので、受け口から戻ってから開閉する
            DraftAction::Settings => cx.defer(crate::windows::toggle_settings),
            DraftAction::Snippets => self.open_palette(PaletteKind::Snippets, window, cx),
            DraftAction::HistoryOlder => self.step_history(HistoryDirection::Older, window, cx),
            DraftAction::HistoryNewer => self.step_history(HistoryDirection::Newer, window, cx),
            DraftAction::HistorySearch => self.open_palette(PaletteKind::History, window, cx),
            DraftAction::New => self.start_new(window, cx),
            DraftAction::Pin => self.toggle_pin(window, cx),
            DraftAction::Delete => self.delete_entry(window, cx),
            DraftAction::Open => self.open_file(window, cx),
            DraftAction::Save => self.save_file(window, cx),
        }
    }

    /// ボタンを押したとき。変換中なら、未確定の文字を確定した内容として扱う（仕様の「テキストウィンドウのボタン」）
    fn press(&mut self, action: DraftAction, window: &mut Window, cx: &mut Context<Self>) {
        if action != DraftAction::Copy {
            self.settle_composition(window, cx);
        }
        self.run_action(action, window, cx);
        if action != DraftAction::Copy && self.palette.is_none() {
            self.focus_input(window, cx);
        }
    }

    /// 変換中なら、未確定の文字を確定した内容として入力欄に残し、変換を終える
    fn settle_composition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.input.read(cx).is_composing() {
            return;
        }
        self.input
            .update(cx, |input, cx| input.unmark_text(window, cx));
        // IME の側の変換も、確定せずに取り消す。残すと IME が残りを確定して、入力欄へ書き足すため。受け口から戻った後に呼ぶ
        #[cfg(windows)]
        if let Some(cancel) = crate::platform::composition_canceller(window) {
            cx.defer(move |_| cancel());
        }
    }

    /// 右上のメニュー。トレイを出さないデスクトップやアイコンが隠れている Windows でも、設定・使い方・終了に届くようにする
    fn menu_button(&self, lang: Lang, settings_key: &str, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let settings_key = format_keys(settings_key, Platform::current());
        icon_button(
            "draft-menu",
            IconName::Menu,
            Msg::DraftMenu.text(lang),
            Msg::DraftMenu.text(lang).into(),
        )
        .map(crate::settings_window::menu_trigger)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            let settings = Msg::DraftMenuSettings.text(lang);
            let key = settings_key.clone();
            // テキストウィンドウを更新している最中なので、どの項目も、受け口から戻ってから行う
            menu.item(
                // キーは GPUI の割り当てでなく設定の値なので、項目の中に自分で並べる
                PopupMenuItem::element(move |_, _| {
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(settings)
                        .when(!key.is_empty(), |this| {
                            this.child(Kbd::label(key.clone()).appearance(false))
                        })
                })
                .accessibility_label(settings)
                .icon(IconName::Settings)
                .on_click(|_, _, cx| cx.defer(|cx| crate::windows::open_settings(cx, None))),
            )
            .item(
                PopupMenuItem::new(Msg::DraftMenuManual.text(lang))
                    .icon(Icon::new(Lucide::CircleQuestionMark))
                    .on_click(|_, _, cx| cx.defer(crate::windows::open_manual)),
            )
            .separator()
            .item(
                PopupMenuItem::new(Msg::DraftMenuQuit.text(lang))
                    .icon(Icon::new(Lucide::Power))
                    .on_click(|_, _, cx| cx.defer(crate::windows::quit)),
            )
        })
        .on_open_change(move |open, window, cx| {
            let open = *open;
            let _ = view.update(cx, |this, cx| {
                this.menu_open = open;
                if open {
                    this.settle_composition(window, cx);
                } else {
                    this.focus_input(window, cx);
                }
                cx.notify();
            });
        })
        .into_any_element()
    }

    fn change_font_size(&mut self, change: FontSizeChange, cx: &mut Context<Self>) {
        let current = cx.global::<Settings>().config.text_font_size;
        let next = next_font_size(current, change);
        if next == current {
            return;
        }
        if let Err(error) = settings::update(cx, |config| config.text_font_size = next) {
            log::warn!("couldn't save the font size: {error}");
        }
        cx.notify();
    }

    /// 履歴の1件を入力欄に出す。古い方へ出したときは先頭に、新しい方へ戻したときは末尾にカーソルを置き、同じキーで続けて移れるようにする
    fn show_entry(
        &mut self,
        entry: String,
        direction: HistoryDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let caret = match direction {
            HistoryDirection::Older => 0,
            HistoryDirection::Newer => entry.len(),
        };
        self.input.update(cx, |input, cx| {
            input.set_value(entry, window, cx);
            input.set_selected_range(caret..caret, cx);
        });
        self.hovered = None;
        cx.notify();
    }

    /// 前・次のボタンと、前の履歴・次の履歴のキー。上下キーと違い、カーソルの行にかかわらず移る
    fn step_history(
        &mut self,
        direction: HistoryDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.value(cx);
        let history = &mut cx.global_mut::<DraftState>().history;
        let entry = match direction {
            HistoryDirection::Older => history.older(&current),
            HistoryDirection::Newer => history.newer(),
        };
        if let Some(entry) = entry {
            self.show_entry(entry, direction, window, cx);
        }
    }

    /// 入力欄の先頭の上キーで古い履歴を、末尾の下キーで新しい履歴を出す。
    /// 先頭・末尾でない見た目の1行目・最終行では、まずその端へカーソルを移す
    fn recall_history(
        &mut self,
        direction: HistoryDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let history = &cx.global::<DraftState>().history;
        let can = match direction {
            HistoryDirection::Older => history.can_go_older(),
            HistoryDirection::Newer => history.can_go_newer(),
        };
        if !can {
            return;
        }
        let state = self.input.read(cx);
        let selection = state.selected_range();
        if !selection.is_empty() {
            return;
        }
        let value = state.value().to_string();
        let cursor = selection.start;
        let (first, last) = caret_rows(state, &value, cursor);
        let at_edge = match direction {
            HistoryDirection::Older => first,
            HistoryDirection::Newer => last,
        };
        if !at_edge {
            return;
        }
        cx.stop_propagation();
        let end = match direction {
            HistoryDirection::Older => 0,
            HistoryDirection::Newer => value.len(),
        };
        if cursor != end {
            self.input
                .update(cx, |input, cx| input.set_selected_range(end..end, cx));
            return;
        }
        self.step_history(direction, window, cx);
    }

    /// 出した直後の状態から書き始める。書きかけは履歴に入れ、「前」で戻せるようにする
    fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.value(cx);
        if current.is_empty()
            && !cx.global::<DraftState>().history.is_browsing()
            && self.palette.is_none()
        {
            return;
        }
        self.replace_draft("", window, cx);
        self.focus_input(window, cx);
        cx.notify();
    }

    /// 書きかけを履歴に入れて、入力欄を `text` に替える。カーソルは先頭に置く
    fn replace_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        draft::set_aside(&self.value(cx), cx);
        self.input
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.palette = None;
        draft::clear_messages(cx);
    }

    fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.global_mut::<DraftState>().history.toggle_pin() {
            return;
        }
        crate::history_file::save(cx);
        self.focus_input(window, cx);
        cx.notify();
    }

    /// 出している履歴を履歴から消し、たどる前に打っていた内容に戻す
    fn delete_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = cx.global_mut::<DraftState>().history.delete() else {
            return;
        };
        crate::history_file::save(cx);
        self.input
            .update(cx, |input, cx| input.set_value(draft, window, cx));
        self.focus_input(window, cx);
        cx.notify();
    }

    /// 定型文に登録する文。一覧を出したときの選択範囲で、選んでいなければ全体
    fn text_to_register(&self, cx: &App) -> String {
        let value = self.value(cx);
        let range = self.selection_before.clone();
        if range.is_empty() {
            value
        } else {
            value.get(range).unwrap_or_default().to_string()
        }
    }

    fn open_palette(&mut self, kind: PaletteKind, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.global::<DraftState>();
        if kind == PaletteKind::History && !state.history.has_entries() {
            return;
        }
        let history = if kind == PaletteKind::History {
            state.history.search_items()
        } else {
            Vec::new()
        };
        self.selection_before = self.input.read(cx).selected_range();
        let target = (kind == PaletteKind::Snippets).then(|| RegisterTarget {
            text: self.text_to_register(cx),
            selected: !self.selection_before.is_empty(),
        });
        let lang = lang(cx);
        let config = &cx.global::<Settings>().config;
        let snippets = config.snippets.clone();
        let empty = match kind {
            PaletteKind::Snippets => crate::palette::snippets_empty_message(
                &config.text_window_keys.settings,
                Platform::current(),
                lang,
            ),
            PaletteKind::History => Msg::HistoryEmpty.text(lang).into(),
        };
        let palette =
            cx.new(|cx| Palette::new(kind, lang, snippets, history, target, empty, window, cx));
        let subscription =
            cx.subscribe_in(&palette, window, |this, _, event, window, cx| match event {
                PaletteEvent::Close => this.close_palette(window, cx),
                PaletteEvent::Pick(picked) => this.pick(picked.clone(), window, cx),
            });
        self._palette_subscription = Some(subscription);
        self.palette = Some(palette);
        self.hovered = None;
        cx.notify();
    }

    /// 一覧だけを閉じ、入力欄のカーソルと選択範囲を出したときのまま戻す
    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        let range = self.selection_before.clone();
        self.input
            .update(cx, |input, cx| input.set_selected_range(range, cx));
        self.focus_input(window, cx);
        cx.notify();
    }

    fn pick(&mut self, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        match picked {
            Picked::Snippet(body) => {
                self.close_palette(window, cx);
                // 差し込みは書き換えなので、履歴をたどっている途中ならそこでやめる。取り消しで戻せる
                cx.global_mut::<DraftState>().history.stop_browsing();
                self.input
                    .update(cx, |input, cx| input.replace(body, window, cx));
            }
            Picked::History(body) => {
                let current = self.value(cx);
                // 位置は今の履歴から引く。一覧を出している間に、ほかのデバイスの履歴を混ぜて並びが変わることがある
                let history = &mut cx.global_mut::<DraftState>().history;
                let index = history
                    .search_items()
                    .into_iter()
                    .find(|item| item.body == body)
                    .map(|item| item.index);
                let entry = index.and_then(|index| history.jump(index, &current));
                self.close_palette(window, cx);
                if let Some(entry) = entry {
                    self.show_entry(entry, HistoryDirection::Older, window, cx);
                }
            }
            Picked::Register { name } => {
                let body = self.text_to_register(cx);
                self.close_palette(window, cx);
                register_snippet(&name, &body, cx);
            }
        }
    }

    /// ファイルの窓を閉じた後の始末。最前面の設定を戻し、前面にしたアプリの中でテキストウィンドウにキーを戻す
    fn end_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.global_mut::<DraftState>().file_dialog_open = false;
        #[cfg(target_os = "macos")]
        crate::platform::after_dialog(window, cx);
        self.focus_input(window, cx);
        cx.notify();
    }

    fn open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !begin_dialog(window, cx) {
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            // ファイルの窓を出せなかったときは、取り消しと分けてエラーを出す
            let mut failed = false;
            let path = match picked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Err(error)) => {
                    log::error!("couldn't show the open dialog: {error:#}");
                    failed = true;
                    None
                }
                _ => None,
            };
            let read = match &path {
                Some(path) => {
                    log::info!("open draft file");
                    let path = path.clone();
                    let bytes = cx
                        .background_spawn(async move { std::fs::read(&path) })
                        .await;
                    Some(bytes.map_err(|error| {
                        log::error!("couldn't read the file: {error}");
                        error.to_string()
                    }))
                }
                None => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                match read.map(|bytes| bytes.and_then(|bytes| draft_file::decode(&bytes))) {
                    Some(Ok(text)) => this.replace_draft(&text, window, cx),
                    Some(Err(code)) => {
                        let description = draft_file_problem(&code, lang(cx));
                        show_file_error(Msg::DraftOpenFailed, description, cx);
                    }
                    None if failed => {
                        show_file_error(Msg::DraftOpenFailed, String::new(), cx);
                    }
                    None => {}
                }
                this.end_dialog(window, cx);
            });
        })
        .detach();
    }

    fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.value(cx);
        if text.is_empty() || !begin_dialog(window, cx) {
            return;
        }
        let directory = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let name = draft_file::suggested_name(&text, Msg::DraftSaveUntitled.text(lang(cx)));
        let picked = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let mut failed = false;
            let path = match picked.await {
                Ok(Ok(path)) => path,
                Ok(Err(error)) => {
                    log::error!("couldn't show the save dialog: {error:#}");
                    failed = true;
                    None
                }
                Err(_) => None,
            };
            let written = match &path {
                Some(path) => {
                    log::info!("save draft file");
                    // 一時ファイルに書いて置き換える形にはしない（docs/platform.md「macOS のサンドボックス」）
                    let target = path.clone();
                    let result = cx
                        .background_spawn(async move {
                            std::fs::write(&target, draft_file::encode(&text))
                        })
                        .await;
                    Some(result.map_err(|error| log::error!("couldn't write the file: {error}")))
                }
                None => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                // ファイルの窓を出せなかったときも、取り消しと分けて保存の失敗として出す
                let written = if failed { Some(Err(())) } else { written };
                match (written, path) {
                    (Some(Ok(())), Some(path)) => {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string());
                        cx.global_mut::<DraftState>().error = None;
                        let notice = Msg::DraftSaved.fmt(lang(cx), &[("name", &name)]);
                        draft::show_notice(notice, cx);
                    }
                    (Some(Err(())), _) => {
                        show_file_error(Msg::DraftSaveFailed, String::new(), cx);
                    }
                    _ => {}
                }
                this.end_dialog(window, cx);
            });
        })
        .detach();
    }

    /// マウスを動かしたら文字の大きさのボタンを出し、止めてから少したったら消す。ボタンの上にある間は消さない
    fn show_font_buttons(&mut self, cx: &mut Context<Self>) {
        let deadline = cx.background_executor().now() + Duration::from_millis(FONT_BUTTONS_MS);
        self.font_buttons_until = Some(deadline);
        if !self.font_buttons {
            self.font_buttons = true;
            cx.notify();
        }
        if std::mem::replace(&mut self.font_buttons_timer, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some(until)) = this.update(cx, |this, _| this.font_buttons_until) else {
                    break;
                };
                let now = cx.background_executor().now();
                if now < until {
                    cx.background_executor().timer(until - now).await;
                    continue;
                }
                let done = this
                    .update(cx, |this, cx| {
                        if this.font_buttons_hovered {
                            this.font_buttons_until =
                                Some(now + Duration::from_millis(FONT_BUTTONS_MS));
                            false
                        } else {
                            this.hide_font_buttons(cx);
                            true
                        }
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
            let _ = this.update(cx, |this, _| this.font_buttons_timer = false);
        })
        .detach();
    }

    fn hide_font_buttons(&mut self, cx: &mut Context<Self>) {
        self.font_buttons_until = None;
        if self.font_buttons {
            self.font_buttons = false;
            cx.notify();
        }
    }

    /// 置き換え辞書で書き換わる範囲を入力欄の装飾にする。IME の変換中は求めない
    fn sync_highlights(&mut self, cx: &mut Context<Self>) {
        let value = self.value(cx);
        let composing = self.input.read(cx).is_composing();
        let replacements = cx.global::<Settings>().config.replacements.clone();
        let dark = cx.theme().is_dark();
        let key = (value.clone(), replacements.clone(), dark);
        if !composing && self.highlights_key.as_ref() == Some(&key) {
            return;
        }
        let highlights = if composing {
            Vec::new()
        } else {
            byte_highlights(&value, &replacements)
        };
        // 色は外観で変わるので、範囲が同じでも外観が変わったら付け直す
        let same_look = self
            .highlights_key
            .as_ref()
            .is_some_and(|old| old.2 == dark);
        self.highlights_key = (!composing).then_some(key);
        if highlights == self.highlights && (same_look || highlights.is_empty()) {
            return;
        }
        self.highlights = highlights;
        let background = if dark {
            rgba(0xfacc1566)
        } else {
            rgba(0xfde04799)
        };
        let decorations = self
            .highlights
            .iter()
            .map(|highlight| {
                gpui_kit::base::input::TextDecoration::new(
                    highlight.range.clone(),
                    HighlightStyle {
                        background_color: Some(background.into()),
                        ..Default::default()
                    },
                )
            })
            .collect();
        let input = self.input.clone();
        cx.defer(move |cx| input.update(cx, |input, cx| input.set_decorations(decorations, cx)));
    }

    /// マウスの下にあるハイライトを探し、置き換えた後の文字列をツールチップで出す
    fn hover_highlight(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let state = self.input.read(cx);
        let found = self.highlights.iter().find_map(|highlight| {
            let start = state.range_to_bounds(&(highlight.range.start..highlight.range.start))?;
            let end = state.range_to_bounds(&(highlight.range.end..highlight.range.end))?;
            let line = end.size.height;
            // 行ごとに、ハイライトが掛かる横の範囲を見る（折り返しで複数の行にまたがることがある）
            let row_top = start.top() + ((position.y - start.top()) / line).floor() * line;
            if position.y < start.top() || position.y >= end.bottom() {
                return None;
            }
            let left = if row_top <= start.top() {
                start.left()
            } else {
                state.input_bounds().left()
            };
            let right = if row_top + line >= end.bottom() {
                end.left()
            } else {
                state.input_bounds().right()
            };
            (position.x >= left && position.x <= right).then(|| Hovered {
                to: highlight.to.clone(),
                x: position.x,
                top: row_top,
                bottom: row_top + line,
            })
        });
        let changed = match (&found, &self.hovered) {
            (Some(a), Some(b)) => a.to != b.to || a.top != b.top,
            (None, None) => false,
            _ => true,
        };
        if changed || found.is_some() {
            self.hovered = found;
            cx.notify();
        }
    }
}

/// ファイルの窓を出す用意をする。もう出していれば何もせず false
fn begin_dialog(window: &Window, cx: &mut App) -> bool {
    if std::mem::replace(&mut cx.global_mut::<DraftState>().file_dialog_open, true) {
        return false;
    }
    #[cfg(target_os = "macos")]
    crate::platform::activate_for_dialog(window, cx);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    true
}

/// ファイルを開く・保存するのに失敗したエラーを出す。前の知らせ（保存しました など）を、エラーと並べて残さない
fn show_file_error(title: Msg, description: String, cx: &mut App) {
    draft::clear_notice(cx);
    draft::show_error(title, description, cx);
}

/// 入力欄の文字の行の高さ
fn line_height(cx: &App) -> Pixels {
    px(f32::from(cx.global::<Settings>().config.text_font_size) * LINE_HEIGHT)
}

/// 置き換えの範囲を、文字数の位置から入力欄の UTF-8 の位置にする
fn byte_highlights(value: &str, replacements: &[Replacement]) -> Vec<Highlight> {
    let matches = text::find_replacement_matches(value, replacements);
    if matches.is_empty() {
        return Vec::new();
    }
    let offsets: Vec<usize> = value
        .char_indices()
        .map(|(offset, _)| offset)
        .chain([value.len()])
        .collect();
    matches
        .into_iter()
        .filter_map(|found| {
            let start = *offsets.get(found.start)?;
            let end = *offsets.get(found.start + found.len)?;
            Some(Highlight {
                range: start..end,
                to: found.to,
            })
        })
        .collect()
}

/// カーソルが見た目の1行目にあるか・最終行にあるか。行は見た目で数え、折り返した行も1行とする。
/// 折り返し位置のカーソルは、履歴に入れ替わらない側の行として数える（上キーでは後の行、下キーでは前の行）
fn caret_rows(state: &TextareaState, value: &str, cursor: usize) -> (bool, bool) {
    let top = |offset: usize| {
        state
            .range_to_bounds(&(offset..offset))
            .map(|bounds| bounds.top())
    };
    let cursor_top = top(cursor);
    let previous = value[..cursor].char_indices().next_back();
    let down_top = cursor_top.map(|cursor_top| match previous {
        Some((offset, ch)) if ch != '\n' => match top(offset) {
            Some(before) if before < cursor_top => before,
            _ => cursor_top,
        },
        _ => cursor_top,
    });
    // 長いテキストでは、見えている行の位置しか分からない。カーソルとその端のどちらかだけが見えていれば、別の行にある。
    // どちらも分からなければ（まだ描いていない）、改行だけで数える
    let same_row = |cursor: Option<Pixels>,
                    end: Option<Pixels>,
                    reached: fn(Pixels, Pixels) -> bool,
                    lines: &str| {
        match (cursor, end) {
            (Some(cursor), Some(end)) => reached(cursor, end),
            (None, None) => !lines.contains('\n'),
            _ => false,
        }
    };
    (
        same_row(
            cursor_top,
            top(0),
            |cursor, end| cursor <= end,
            &value[..cursor],
        ),
        same_row(
            down_top,
            top(value.len()),
            |cursor, end| cursor >= end,
            &value[cursor..],
        ),
    )
}

/// テキストのフォントの設定を、GPUI の書体にする。先頭から入っている書体を使い、総称は OS 標準の書体に読み替え、
/// 後ろに OS 標準の受け皿を付ける。入っているかは、入っている書体の一覧の名前に
/// 無ければ、`resolves`（書体を OS に引かせる）で決める。Windows の一覧は利用者の言語の名前だけを返し、日本語の Windows では
/// `Meiryo` が一覧に無いが、DirectWrite はどの言語の名前でも引けるため
fn draft_font(setting: &str, installed: &[String], resolves: impl Fn(&str) -> bool) -> Font {
    let system = ".SystemUIFont".to_string();
    let mut names: Vec<String> = font_families(setting)
        .into_iter()
        .map(|family| match family {
            FontFamily::Named(name) => name,
            FontFamily::Generic(GenericFamily::Monospace | GenericFamily::UiMonospace) => {
                crate::platform::monospace_font().into()
            }
            FontFamily::Generic(_) => system.clone(),
        })
        .filter(|name| {
            name.starts_with('.')
                || installed.iter().any(|font| font.eq_ignore_ascii_case(name))
                || resolves(name)
        })
        .collect();
    names.push(system);
    let family = names.remove(0);
    Font {
        family: family.into(),
        fallbacks: Some(FontFallbacks::from_fonts(names)),
        ..font(".SystemUIFont")
    }
}

/// `name` の書体を OS が引けるか。引けなければ GPUI は受け皿の書体を返すので、返った書体の名前で見分ける
fn resolves_to_itself(text_system: &gpui_kit::TextSystem, name: &str) -> bool {
    let id = text_system.resolve_font(&font(name.to_string()));
    text_system
        .get_font_for_id(id)
        .is_some_and(|resolved| resolved.family.eq_ignore_ascii_case(name))
}

/// 入っている書体の名前。窓を作るたびに引くと遅いので、初めの1回だけ引く
#[derive(Default)]
struct InstalledFonts(Option<Vec<String>>);
impl Global for InstalledFonts {}

fn installed_fonts(window: &Window, cx: &mut App) -> Vec<String> {
    if !cx.has_global::<InstalledFonts>() {
        cx.set_global(InstalledFonts::default());
    }
    if cx.global::<InstalledFonts>().0.is_none() {
        let names = window.text_system().all_font_names();
        cx.global_mut::<InstalledFonts>().0 = Some(names);
    }
    cx.global::<InstalledFonts>().0.clone().unwrap_or_default()
}

/// 定型文の並びの末尾に足して保存し、知らせる。同じ本文の定型文がもうあれば足さない
fn register_snippet(name: &str, body: &str, cx: &mut App) {
    let lang = lang(cx);
    if body.trim().is_empty() {
        return;
    }
    if cx
        .global::<Settings>()
        .config
        .snippets
        .iter()
        .any(|snippet| snippet.body == body)
    {
        log::info!("add snippet: already registered");
        draft::show_notice(Msg::DraftSnippetAlreadyRegistered.text(lang).into(), cx);
        return;
    }
    log::info!("add snippet");
    let snippet = new_snippet(name, body);
    let added = snippet.clone();
    let not_added = snippet.clone();
    let failed = move |code: &str, cx: &mut App| {
        log::warn!("couldn't add the snippet: {code}");
        let description = settings_save_problem(code, lang).unwrap_or_default();
        draft::clear_notice(cx);
        draft::show_error(Msg::DraftSnippetRegisterFailed, description.into(), cx);
    };
    let saved = settings::update_then(
        cx,
        |config| config.snippets.push(snippet),
        move |result, cx| {
            if let Err(code) = result {
                crate::windows::snippet_not_added(not_added, cx);
                failed(code, cx);
            }
        },
    );
    match saved {
        Ok(()) => {
            // 開いている設定画面の並びにも足す。足さないと、次に設定画面で直したときに、足す前の並びで保存して消してしまう
            crate::windows::snippet_added(added, cx);
            draft::show_notice(Msg::DraftSnippetRegistered.text(lang).into(), cx)
        }
        Err(code) => failed(&code, cx),
    }
}

fn icon_button(id: &'static str, icon: impl Into<Icon>, label: &str, tooltip: String) -> Button {
    Button::new(id)
        .ghost()
        .tab_stop(false)
        .icon(icon)
        .accessibility_label(label.to_owned())
        .tooltip(tooltip)
}

impl Render for DraftView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_highlights(cx);
        let lang = lang(cx);
        let platform = Platform::current();
        let theme = cx.theme().clone();
        let dark = theme.is_dark();
        let show_buttons = cx.global::<Settings>().config.show_text_window_buttons;
        // ボタンの列ごと消えたメニューは、閉じた知らせを出さない。フォーカスもメニューと一緒に消えるので、入力欄へ戻す
        if self.menu_open && !show_buttons {
            self.menu_open = false;
            cx.defer_in(window, |this, window, cx| this.focus_input(window, cx));
        }
        let settings = cx.global::<Settings>();
        let config = &settings.config;
        let keys = config.text_window_keys.clone();
        let font_size = config.text_font_size;
        let background = theme.background.opacity(crate::draft::background_alpha(cx));
        let configured_color = if dark {
            &config.text_color_dark
        } else {
            &config.text_color_light
        };
        let text_color =
            crate::settings_window::hex_color(configured_color).unwrap_or(theme.foreground);
        let guidance_color = crate::theme::default_color(if dark {
            GUIDANCE_COLOR_DARK
        } else {
            GUIDANCE_COLOR_LIGHT
        });
        let guidance = crate::settings_window::guidance_text(config.input_guidance.as_deref(), cx);
        let font_setting = config.text_font_family.clone();
        let installed = installed_fonts(window, cx);
        let text_system = window.text_system().clone();
        let font = draft_font(&font_setting, &installed, |name| {
            resolves_to_itself(&text_system, name)
        });
        let state = cx.global::<DraftState>();
        let history = &state.history;
        let has_entries = history.has_entries();
        let browsing = history.is_browsing();
        let can_older = history.can_go_older();
        let can_newer = history.can_go_newer();
        let can_pin = history.can_pin();
        let pinned = history.current_pinned();
        let pin_limit = history.pin_limit();
        let notice = state.notice.clone();
        let error = state.error.clone();
        let empty = self.input.read(cx).value().is_empty();
        let narrow = window.viewport_size().width < px(NARROW_WIDTH);
        let overlay_open = self.palette.is_some() || self.menu_open;
        let hint = |label: Msg, key: &str| key_hint(label.text(lang), key, platform, lang);
        // キーを文の中に書く案内。割り当てを外していれば、キーに触れない文にする
        let history_hint = |plain: Msg, with_key: Msg, key: &str| {
            if key.is_empty() {
                plain.text(lang).to_string()
            } else {
                with_key.fmt(lang, &[("keys", &format_keys(key, platform))])
            }
        };

        let top = show_buttons.then(|| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .when(has_entries, |this| {
                    this.child(
                        Button::new("draft-older")
                            .ghost()
                            .tab_stop(false)
                            .icon(IconName::ChevronLeft)
                            .label(Msg::DraftHistoryOlder.text(lang))
                            .disabled(!can_older)
                            .tooltip(history_hint(
                                Msg::DraftHistoryOlderHint,
                                Msg::DraftHistoryOlderHintKey,
                                &keys.history_older,
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.press(DraftAction::HistoryOlder, window, cx)
                            })),
                    )
                    .child(
                        Button::new("draft-newer")
                            .ghost()
                            .tab_stop(false)
                            .label(Msg::DraftHistoryNewer.text(lang))
                            .child(Icon::new(IconName::ChevronRight))
                            .disabled(!can_newer)
                            .tooltip(history_hint(
                                Msg::DraftHistoryNewerHint,
                                Msg::DraftHistoryNewerHintKey,
                                &keys.history_newer,
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.press(DraftAction::HistoryNewer, window, cx)
                            })),
                    )
                    .child(
                        icon_button(
                            "draft-history-search",
                            IconName::Search,
                            Msg::DraftHistorySearch.text(lang),
                            hint(Msg::DraftHistorySearch, &keys.history_search),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.press(DraftAction::HistorySearch, window, cx)
                        })),
                    )
                    // 履歴の操作なので、履歴のボタンの並びに置く。押せるのは履歴を出しているときだけ
                    .child(
                        icon_button(
                            "draft-delete",
                            Icon::new(Lucide::Trash),
                            Msg::DraftDeleteFromHistory.text(lang),
                            hint(Msg::DraftDeleteFromHistory, &keys.delete),
                        )
                        .disabled(!browsing)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.press(DraftAction::Delete, window, cx)
                        })),
                    )
                    .child(
                        icon_button(
                            "draft-pin",
                            Icon::new(Lucide::Pin),
                            Msg::DraftPin.text(lang),
                            if browsing && !can_pin {
                                Msg::DraftPinsFull.fmt(lang, &[("count", &pin_limit)])
                            } else {
                                hint(Msg::DraftPin, &keys.pin)
                            },
                        )
                        .disabled(!can_pin)
                        .selected(pinned)
                        .toggled(pinned)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.press(DraftAction::Pin, window, cx)
                        })),
                    )
                })
                .child(
                    div()
                        .ml_auto()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child({
                            let button = Button::new("draft-snippets")
                                .ghost()
                                .tab_stop(false)
                                .icon(Icon::new(Lucide::TextQuote))
                                .accessibility_label(Msg::DraftSnippets.text(lang))
                                .tooltip(hint(Msg::DraftSnippetsHint, &keys.snippets))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.press(DraftAction::Snippets, window, cx)
                                }));
                            // 列が狭いとき（最小の幅の近く）は、アイコンだけにする
                            if narrow {
                                button
                            } else {
                                button.label(Msg::DraftSnippets.text(lang))
                            }
                        })
                        .child(self.menu_button(lang, &keys.settings, cx)),
                )
        });

        let font_size_buttons = (show_buttons && self.font_buttons && !overlay_open).then(|| {
            let buttons = [
                (
                    "draft-font-smaller",
                    Lucide::AArrowDown,
                    Msg::DraftFontSmaller,
                    FontSizeChange::Smaller,
                    font_size <= MIN_DRAFT_FONT_SIZE,
                ),
                (
                    "draft-font-larger",
                    Lucide::AArrowUp,
                    Msg::DraftFontLarger,
                    FontSizeChange::Larger,
                    font_size >= MAX_DRAFT_FONT_SIZE,
                ),
                (
                    "draft-font-reset",
                    Lucide::ALargeSmall,
                    Msg::DraftFontReset,
                    FontSizeChange::Reset,
                    font_size == DEFAULT_DRAFT_FONT_SIZE,
                ),
            ];
            div()
                .id("draft-font-size-buttons")
                .absolute()
                .top_2()
                .right_2()
                .flex()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background.opacity(0.9))
                .shadow_sm()
                .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                    this.font_buttons_hovered = *hovered;
                }))
                .children(
                    buttons
                        .into_iter()
                        .map(|(id, icon, label, change, disabled)| {
                            let tooltip = Msg::KeyHint.fmt(
                                lang,
                                &[
                                    ("label", &label.text(lang)),
                                    ("keys", &font_size_key_label(change, platform)),
                                ],
                            );
                            icon_button(id, Icon::new(icon), label.text(lang), tooltip)
                                .disabled(disabled)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.change_font_size(change, cx);
                                    this.focus_input(window, cx);
                                }))
                        }),
                )
        });

        let editor = div()
            .id("draft-editor")
            .relative()
            .flex_1()
            .min_h_0()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                // 一覧を出している間は、その下の入力欄のハイライトにツールチップを出さない
                if this.palette.is_none() {
                    this.hover_highlight(event.position, cx)
                }
            }))
            .child(
                Textarea::new(&self.input)
                    .h_full()
                    .aria_label(Msg::DraftLabel.text(lang))
                    .font(font.clone())
                    .text_size(px(f32::from(font_size)))
                    .line_height(line_height(cx))
                    .text_color(text_color)
                    // ライトの入力欄は窓と同じ色で塗るので、窓の背景に任せる。塗ると、背景を透かしても入力欄の後ろが見えない
                    .when(!dark, |this| this.bg(transparent_black())),
            )
            // 入力欄の案内。プレースホルダーは原則使わないが、使い方を伝える場所がほかにないので、ここだけ意図して置く。
            // 入力した文字と見間違えないよう、緑みの薄い色の斜体にする
            .when(empty && !guidance.is_empty(), |this| {
                this.child(
                    div()
                        .id("draft-guidance")
                        // gpui-kit の入力欄のプレースホルダーでなく自前で描くので、読み上げには文として出す
                        .role(Role::Label)
                        .aria_value(guidance.clone())
                        .test_support()
                        .absolute()
                        .top(px(INPUT_PADDING_Y))
                        .left(px(INPUT_PADDING_X))
                        .right(px(INPUT_PADDING_X))
                        // 大きい文字と小さい窓で入りきらない分は切り、下の列に重ねない
                        .bottom(px(INPUT_PADDING_Y))
                        .overflow_hidden()
                        .font(font)
                        .text_size(px(f32::from(font_size)))
                        .line_height(line_height(cx))
                        .italic()
                        .text_color(guidance_color)
                        .child(guidance.clone())
                        .test_text(guidance),
                )
            })
            .children(font_size_buttons);

        let tooltip = self.hovered.as_ref().map(|hovered| {
            let text = if hovered.to.is_empty() {
                Msg::DraftReplacementPreviewRemoved.text(lang).to_string()
            } else {
                hovered.to.clone()
            };
            // ハイライトの上（余地がなければ下）に出す
            let (corner, y) = if hovered.top > px(40.) {
                (Anchor::BottomLeft, hovered.top - px(4.))
            } else {
                (Anchor::TopLeft, hovered.bottom + px(4.))
            };
            deferred(
                anchored()
                    .anchor(corner)
                    .position(point(hovered.x, y))
                    .snap_to_window_with_margin(px(4.))
                    .child(
                        div()
                            .max_w(px(320.))
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.popover)
                            .text_color(theme.popover_foreground)
                            // 余白と文字の大きさは gpui-kit の Tooltip（tooltip.rs）と同じにする
                            .px_2()
                            .py_0p5()
                            .text_sm()
                            .shadow_md()
                            .child(text),
                    ),
            )
        });

        let bottom =
            show_buttons.then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    // 新規は、メモアプリと同じく左端に置き、決定の操作（コピー）と離す
                    .child(
                        icon_button(
                            "draft-new",
                            Icon::new(Lucide::SquarePen),
                            Msg::DraftNew.text(lang),
                            hint(Msg::DraftNew, &keys.new),
                        )
                        .disabled(empty && !browsing)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.press(DraftAction::New, window, cx)
                        })),
                    )
                    // 開く・保存は、エディターのツールバーと同じく新規の隣に並べる
                    .child(
                        icon_button(
                            "draft-open",
                            IconName::FolderOpen,
                            Msg::DraftOpen.text(lang),
                            hint(Msg::DraftOpen, &keys.open),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.press(DraftAction::Open, window, cx)
                        })),
                    )
                    .child(
                        icon_button(
                            "draft-save",
                            Icon::new(Lucide::Save),
                            Msg::DraftSave.text(lang),
                            hint(Msg::DraftSave, &keys.save),
                        )
                        .disabled(empty)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.press(DraftAction::Save, window, cx)
                        })),
                    )
                    // 決定の操作を右に置く。ツールチップは、ラベルを繰り返さずにキーだけを出す
                    .child(
                        Button::new("draft-copy")
                            .primary()
                            .tab_stop(false)
                            .ml_auto()
                            .label(Msg::DraftCopy.text(lang))
                            .when(!keys.copy.is_empty(), |this| {
                                this.tooltip(format_keys(&keys.copy, platform))
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.press(DraftAction::Copy, window, cx)
                            })),
                    )
            });

        let content = div()
            .id("draft-root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .bg(background)
            .text_color(theme.foreground)
            .on_mouse_move(
                cx.listener(|this, _: &MouseMoveEvent, _, cx| this.show_font_buttons(cx)),
            )
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered {
                    this.hide_font_buttons(cx);
                    this.hovered = None;
                }
            }))
            .children(top)
            .child(editor)
            .children(notice.map(|notice| {
                div()
                    .id("draft-notice")
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(Icon::new(IconName::CircleCheck).size_4().flex_none())
                    // 役割の無い要素はアクセシビリティに出ず、VoiceOver が知らせを読めないので、設定の文と同じく Label にする
                    .child(
                        div()
                            .id("draft-notice-text")
                            .role(Role::Label)
                            .aria_value(notice.clone())
                            .truncate()
                            .child(notice),
                    )
            }))
            .children(bottom)
            .children(error.map(|(title, description)| {
                let (spoken, alert) = if description.is_empty() {
                    (title.to_string(), Alert::error("draft-error", title))
                } else {
                    (
                        format!("{title} {description}"),
                        Alert::error("draft-error", description).title(title),
                    )
                };
                crate::settings_window::spoken_alert("draft-error-text", spoken, alert)
            }))
            .children(self.palette.clone())
            .children(tooltip);
        crate::title_bar::wrap(
            content.into_any_element(),
            "Mawok",
            window,
            crate::draft::close_requested,
            Some(crate::draft::frame_pressed),
        )
    }
}

#[cfg(test)]
impl DraftView {
    pub(crate) fn palette_kind(&self, cx: &App) -> Option<PaletteKind> {
        self.palette.as_ref().map(|palette| palette.read(cx).kind())
    }
    pub(crate) fn palette_labels(&self, cx: &App) -> Vec<String> {
        self.palette
            .as_ref()
            .map(|palette| palette.read(cx).labels(cx))
            .unwrap_or_default()
    }
    pub(crate) fn palette_pins(&self, cx: &App) -> Vec<bool> {
        self.palette
            .as_ref()
            .map(|palette| palette.read(cx).pins(cx))
            .unwrap_or_default()
    }
    pub(crate) fn palette_scroll(&self, cx: &App) -> gpui_kit::ScrollHandle {
        self.palette.as_ref().unwrap().read(cx).scroll_for_test()
    }
    pub(crate) fn palette_status(&self, cx: &App) -> Option<String> {
        self.palette
            .as_ref()
            .and_then(|palette| palette.read(cx).status_for_test(cx))
    }
    pub(crate) fn palette_filter(
        &self,
        cx: &App,
    ) -> Entity<gpui_kit::component::input::InputState> {
        self.palette.as_ref().unwrap().read(cx).filter_for_test()
    }
    pub(crate) fn highlight_ranges(&self) -> Vec<(Range<usize>, String)> {
        self.highlights
            .iter()
            .map(|highlight| (highlight.range.clone(), highlight.to.clone()))
            .collect()
    }
}
