//! テキストウィンドウの画面のテスト。
use std::time::Duration;

use gpui_kit::{
    AnyWindowHandle, Entity, Focusable as _, TestAppContext, WindowBackgroundAppearance, point, px,
    test::{TestEventExt, TestWindowExt},
};
use mawok_core::{
    config::{Language, Snippet},
    draft_keys::{DraftAction, Platform},
    messages::Msg,
    test_support::TempDir,
    ui::keys::format_keys,
};

use super::{
    activate, advance, choose_menu_item, click, compose_into, config, configure, copy,
    desktop_hotkey, directory, history, lang, lose_focus, on, open_text_window, painted_alpha,
    press, primary, replacement, saved, saved_history, settings_shown, setup, snapshot, snippet,
    text, text_window, texts,
};
use crate::{
    draft::{self, DraftState},
    draft_view::DraftView,
    palette::PaletteKind,
};

fn view(cx: &mut TestAppContext) -> Entity<DraftView> {
    cx.update(|cx| {
        cx.global::<DraftState>()
            .view
            .clone()
            .and_then(|view| view.upgrade())
            .expect("text window is shown")
    })
}

fn selection(cx: &mut TestAppContext) -> std::ops::Range<usize> {
    cx.update(|cx| {
        cx.global::<DraftState>()
            .input
            .as_ref()
            .unwrap()
            .read(cx)
            .selected_range()
    })
}

fn set_selection(cx: &mut TestAppContext, range: std::ops::Range<usize>) {
    cx.update(|cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        input.update(cx, |input, cx| input.set_selected_range(range, cx));
    });
}

fn input_focused(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    on(cx, handle, |window, cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        input.read(cx).focus_handle(cx).is_focused(window)
    })
}

fn notice(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.global::<DraftState>().notice.clone())
}

fn error(cx: &mut TestAppContext) -> Option<(String, String)> {
    cx.update(|cx| cx.global::<DraftState>().error.clone())
}

fn palette(cx: &mut TestAppContext) -> Option<PaletteKind> {
    let view = view(cx);
    cx.update(|cx| view.read(cx).palette_kind(cx))
}

fn palette_labels(cx: &mut TestAppContext) -> Vec<String> {
    let view = view(cx);
    cx.update(|cx| view.read(cx).palette_labels(cx))
}

fn palette_status(cx: &mut TestAppContext) -> Option<String> {
    let view = view(cx);
    cx.update(|cx| view.read(cx).palette_status(cx))
}

/// 起動し直したときと同じに、履歴をファイルから読む
fn reload_history(cx: &mut TestAppContext) {
    let size = config(cx, |c| c.text_history_size);
    cx.update(|cx| {
        cx.global_mut::<DraftState>().history =
            mawok_core::ui::history::DraftHistory::new(size as usize);
        crate::history_file::start(cx);
    });
    cx.run_until_parked();
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    on(cx, handle, |window, cx| window.input(text, cx));
}

fn compose(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    on(cx, handle, |window, cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        compose_into(&input, text, 0..0, window, cx);
        assert!(input.read(cx).is_composing());
    });
}

/// 描き直さずに、部品があるかを見る（`disabled` も同じ）。描き直すと、変更が描き直しを頼み忘れていても通るため
fn exists(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> bool {
    on(cx, handle, |window, _| window.try_find(id).is_some())
}

fn disabled(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> bool {
    on(cx, handle, |window, _| {
        window.find(id).disabled() == Some(true)
    })
}

// --- 文字の大きさ ---

#[gpui_kit::test]
fn 文字の大きさのキーで変えて保存し_端では変えない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-font-size-keys");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    press(cx, handle, &primary("="));
    assert_eq!(config(cx, |c| c.text_font_size), 17);
    // 保存したファイルから読み直しても同じ
    assert_eq!(saved(&dir).text_font_size, 17);
    press(cx, handle, &primary("-"));
    press(cx, handle, &primary("-"));
    assert_eq!(config(cx, |c| c.text_font_size), 15);
    press(cx, handle, &primary("0"));
    assert_eq!(config(cx, |c| c.text_font_size), 16);
    configure(cx, |c| c.text_font_size = 32);
    press(cx, handle, &primary("="));
    assert_eq!(config(cx, |c| c.text_font_size), 32);
    // 一覧を出していて入力欄の外にフォーカスがあっても効く
    press(cx, handle, &primary("k"));
    press(cx, handle, &primary("-"));
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(config(cx, |c| c.text_font_size), 31);
    assert_eq!(text(cx), "");
}

#[gpui_kit::test]
fn マウスを動かすと文字の大きさのボタンが出て_キーや2秒で消える(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-font-size-buttons");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    assert!(!exists(cx, handle, "draft-font-larger"));
    on(cx, handle, |window, cx| {
        window.pointer_move(point(px(100.), px(100.)), None, cx)
    });
    assert!(exists(cx, handle, "draft-font-larger"));
    // ボタンで大きくすると、入力欄にフォーカスを戻す
    click(cx, handle, "draft-font-larger");
    assert_eq!(config(cx, |c| c.text_font_size), 17);
    assert!(input_focused(cx, handle));
    // 既定の大きさでないので戻すボタンを押せる。キーを打つと消える
    assert!(!disabled(cx, handle, "draft-font-reset"));
    type_in(cx, handle, "a");
    assert!(!exists(cx, handle, "draft-font-larger"));
    on(cx, handle, |window, cx| {
        window.pointer_move(point(px(120.), px(100.)), None, cx)
    });
    assert!(exists(cx, handle, "draft-font-larger"));
    advance(cx, Duration::from_millis(2100));
    assert!(!exists(cx, handle, "draft-font-larger"));
    // 「ボタンを表示」がオフなら出さない
    configure(cx, |c| c.show_text_window_buttons = false);
    on(cx, handle, |window, cx| {
        window.pointer_move(point(px(100.), px(120.)), None, cx)
    });
    assert!(!exists(cx, handle, "draft-font-larger"));
}

// --- 背景の透過 ---

#[gpui_kit::test]
fn 背景を透かすと_窓と入力欄の塗りだけが薄くなる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-transparent-paint");
    setup(cx, &dir);
    for theme in [
        mawok_core::config::Theme::Light,
        mawok_core::config::Theme::Dark,
    ] {
        configure(cx, |c| {
            c.theme = theme;
            c.text_window_opacity = 100;
        });
        let handle = text_window(cx).unwrap_or_else(|| open_text_window(cx));
        let appearance = |cx: &mut TestAppContext| cx.update(|cx| draft::background_appearance(cx));
        assert_eq!(painted_alpha(cx, handle), 1., "{theme:?}");
        // 透かさない間は、OS に不透明な窓として渡す
        assert_eq!(appearance(cx), WindowBackgroundAppearance::Opaque);
        configure(cx, |c| c.text_window_opacity = 40);
        assert_eq!(appearance(cx), WindowBackgroundAppearance::Transparent);
        let alpha = painted_alpha(cx, handle);
        assert!((alpha - 0.4).abs() < 0.01, "{theme:?}: {alpha}");
    }
}

// --- 案内・ボタン ---

#[gpui_kit::test]
fn 空の入力欄の案内にデスクトップのキーを出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-guidance-desktop-hotkey");
    let calls = setup(cx, &dir);
    desktop_hotkey(
        &calls,
        "Ctrl+Shift+Space",
        Some("CommandOrControl+Shift+Space"),
        true,
    );
    let handle = open_text_window(cx);
    let key = mawok_core::ui::keys::format_keys(
        "CommandOrControl+Shift+Space",
        mawok_core::draft_keys::Platform::current(),
    );
    let shown = texts(cx, handle);
    assert!(shown.iter().any(|text| text.contains(&key)), "{shown:?}");
}

#[gpui_kit::test]
fn 空の入力欄に案内を出し_打つと消え_空にすると戻る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-guidance");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    assert!(exists(cx, handle, "draft-guidance"));
    type_in(cx, handle, "a");
    assert!(!exists(cx, handle, "draft-guidance"));
    press(cx, handle, "backspace");
    assert!(exists(cx, handle, "draft-guidance"));
    // 案内を空にしていたら、何も出さない
    configure(cx, |c| c.input_guidance = Some(String::new()));
    assert!(!exists(cx, handle, "draft-guidance"));
}

#[gpui_kit::test]
fn 履歴がないうちは前と次を出さず_コピーすると出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-buttons");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    for id in ["draft-snippets", "draft-menu", "draft-copy", "draft-new"] {
        assert!(exists(cx, handle, id), "{id}");
    }
    assert!(!exists(cx, handle, "draft-older"));
    assert!(!exists(cx, handle, "draft-newer"));
    // 空なら新規と保存は押せない
    assert!(disabled(cx, handle, "draft-new"));
    assert!(disabled(cx, handle, "draft-save"));
    type_in(cx, handle, "one");
    click(cx, handle, "draft-copy");
    assert_eq!(calls.borrow().copies[0].0, "one");
    let handle = open_text_window(cx);
    assert!(exists(cx, handle, "draft-older"));
    assert!(!disabled(cx, handle, "draft-older"));
    assert!(disabled(cx, handle, "draft-newer"));
    // 設定でオフにすると、上下どちらの列も出さない
    configure(cx, |c| c.show_text_window_buttons = false);
    for id in ["draft-older", "draft-menu", "draft-copy", "draft-new"] {
        assert!(!exists(cx, handle, id), "{id}");
    }
}

/// ツールチップは、読み上げでは説明として届く
#[gpui_kit::test]
fn 右下のボタンのキーはツールチップにだけ出し_割り当てを外すと出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-copy-button");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    for (language, label) in [
        (Language::Ja, "コピーして閉じる"),
        (Language::En, "Copy and close"),
    ] {
        for key in ["CommandOrControl+Enter", "CommandOrControl+KeyG", ""] {
            configure(cx, |c| {
                c.language = language;
                *c.text_window_keys.get_mut(DraftAction::Copy) = key.into();
            });
            let button = snapshot(cx, handle, "draft-copy");
            assert_eq!(button.label(), Some(label), "{language:?} {key}");
            let shown = format_keys(key, Platform::current());
            assert_eq!(
                button.description(),
                (!key.is_empty()).then_some(shown.as_str()),
                "{language:?} {key}"
            );
        }
    }
}

#[gpui_kit::test]
fn コピーできなければエラーの帯を出してテキストとフォーカスを残す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-copy-failed");
    let calls = setup(cx, &dir);
    calls.borrow_mut().copy_error = Some("os error: access denied".into());
    let handle = open_text_window(cx);
    type_in(cx, handle, "keep");
    click(cx, handle, "draft-copy");
    assert!(text_window(cx).is_some());
    assert_eq!(text(cx), "keep");
    let lang = lang(cx);
    // エラーの原文は出さない
    assert_eq!(
        error(cx),
        Some((Msg::CopyFailed.text(lang).into(), String::new()))
    );
    assert!(input_focused(cx, handle));
    assert!(history(cx).is_empty());
    // コピーできたら帯を消す
    calls.borrow_mut().copy_error = None;
    press(cx, handle, &primary("enter"));
    assert_eq!(error(cx), None);
}

#[gpui_kit::test]
fn ファイルの窓を出したまま閉じても_出し直すとファイルの窓の印を下ろす(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-file-dialog-left");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    cx.update(|cx| cx.global_mut::<DraftState>().file_dialog_open = true);
    press(cx, handle, "escape");
    open_text_window(cx);
    assert!(!cx.update(|cx| cx.global::<DraftState>().file_dialog_open));
}

#[gpui_kit::test]
fn tab_はタブ文字を入れ_フォーカスを入力欄に残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-tab");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "a");
    press(cx, handle, "tab");
    type_in(cx, handle, "b");
    assert_eq!(text(cx), "a\tb");
    assert!(input_focused(cx, handle));
    // 選んでいる文字は、ほかの文字を打ったときと同じく置き換える
    set_selection(cx, 0..3);
    press(cx, handle, "tab");
    assert_eq!(text(cx), "\t");
    assert_eq!(selection(cx), 1..1);
}

#[gpui_kit::test]
fn 設定で変えたキーでコピーし_元のキーではコピーしない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-custom-copy-key");
    let calls = setup(cx, &dir);
    configure(cx, |c| c.text_window_keys.copy = "Alt+KeyC".into());
    let handle = open_text_window(cx);
    type_in(cx, handle, "x");
    press(cx, handle, &primary("enter"));
    assert!(calls.borrow().copies.is_empty());
    press(cx, handle, "alt-c");
    assert_eq!(calls.borrow().copies[0].0, "x");
}

/// GPUI は、Shift で打つ数字や記号のキーから Shift を外して渡す。macOS と Windows は Shift を OS から読むので、Linux だけで見る
#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn shift_と数字に割り当てたキーが効く(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, Modifiers, ModifiersChangedEvent};
    let dir = TempDir::new("mawok-shift-digit");
    let calls = setup(cx, &dir);
    configure(cx, |c| {
        c.text_window_keys.copy = "CommandOrControl+Shift+Digit1".into()
    });
    let handle = open_text_window(cx);
    type_in(cx, handle, "x");
    // Shift を押していなければ、別のキー
    press(cx, handle, "ctrl-1");
    assert!(calls.borrow().copies.is_empty());
    on(cx, handle, |window, cx| {
        let event = ModifiersChangedEvent {
            modifiers: Modifiers {
                control: true,
                shift: true,
                ..Modifiers::default()
            },
            ..ModifiersChangedEvent::default()
        };
        window.dispatch_event(event.to_platform_input(), cx);
        window.press("ctrl-!", cx);
    });
    assert_eq!(calls.borrow().copies[0].0, "x");
}

#[gpui_kit::test]
fn 今は使えない操作のキーでは何もしない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-unusable-key");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("pageup"));
    // 履歴が空なら検索の一覧も開かない
    press(cx, handle, &primary("r"));
    assert_eq!(text(cx), "draft");
    assert_eq!(palette(cx), None);
}

// --- 履歴 ---

#[gpui_kit::test]
fn 先頭の上キーで古い方へ出し_末尾の下キーで打っていた内容に戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-arrows");
    setup(cx, &dir);
    copy(cx, "first");
    let handle = copy(cx, "second");
    type_in(cx, handle, "draft");
    press(cx, handle, "home");
    press(cx, handle, "up");
    assert_eq!(text(cx), "second");
    // 古い方へ出したときは先頭にカーソルを置き、続けて上キーで移れる
    assert_eq!(selection(cx), 0..0);
    press(cx, handle, "up");
    assert_eq!(text(cx), "first");
    // 末尾でない所の下キーは、まず末尾へ移る
    press(cx, handle, "down");
    assert_eq!(text(cx), "first");
    assert_eq!(selection(cx), 5..5);
    press(cx, handle, "down");
    assert_eq!(text(cx), "second");
    // 新しい方へ戻したときは末尾にカーソルを置く
    assert_eq!(selection(cx), 6..6);
    press(cx, handle, "down");
    assert_eq!(text(cx), "draft");
}

#[gpui_kit::test]
fn 一行目の途中の上キーは先頭へ移り_二行目以降では履歴を出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-rows");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    type_in(cx, handle, "ab\ncd");
    // 2行目の上キーは行を移るだけ
    set_selection(cx, 4..4);
    press(cx, handle, "up");
    assert_eq!(text(cx), "ab\ncd");
    // 1行目の途中は先頭へ移り、もう一度で履歴を出す
    set_selection(cx, 1..1);
    press(cx, handle, "up");
    assert_eq!(text(cx), "ab\ncd");
    assert_eq!(selection(cx), 0..0);
    press(cx, handle, "up");
    assert_eq!(text(cx), "old");
    // 最終行の途中の下キーは末尾へ移り、もう一度で戻る
    press(cx, handle, "down");
    assert_eq!(text(cx), "old");
    assert_eq!(selection(cx), 3..3);
    press(cx, handle, "down");
    assert_eq!(text(cx), "ab\ncd");
}

/// 入力欄は見えている行の位置しか教えない。見えていない端の行を、折り返した段落の途中のカーソルの行と取り違えない
#[gpui_kit::test]
fn 長いテキストの折り返した段落の途中では_上下キーで端へ飛ばない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-long");
    setup(cx, &dir);
    let paragraph = "word ".repeat(200);
    let lines = vec!["line"; 300].join("\n");
    // 先頭が長い段落のテキストの、段落の途中で上キー
    let first = format!("{paragraph}\n{lines}");
    let handle = copy(cx, "old");
    let insert = |cx: &mut TestAppContext, text: &str| {
        let input = cx.update(|cx| cx.global::<DraftState>().input.clone().unwrap());
        let text = text.to_owned();
        on(cx, handle, |window, cx| {
            input.update(cx, |input, cx| input.replace(text, window, cx));
            window.render_frame(cx);
        });
    };
    let press_at = |cx: &mut TestAppContext, at: usize, key: &str| {
        set_selection(cx, at..at);
        on(cx, handle, |window, cx| window.render_frame(cx));
        press(cx, handle, key);
        selection(cx).start
    };
    insert(cx, &first);
    let moved = press_at(cx, 500, "up");
    assert!(0 < moved && moved < 500, "{moved}");
    assert_eq!(text(cx), first);
    // 端の行では、端へ移ってから履歴を出す
    assert_eq!(press_at(cx, 2, "up"), 0);
    press(cx, handle, &primary("a"));
    press(cx, handle, "backspace");

    // 末尾が長い段落の履歴を出しているときの、段落の途中で下キー
    let last = format!("{lines}\n{paragraph}end");
    insert(cx, &last);
    press(cx, handle, &primary("enter"));
    let handle = open_text_window(cx);
    press(cx, handle, &primary("pageup"));
    assert_eq!(text(cx), last);
    let at = lines.len() + 1 + 2;
    set_selection(cx, at..at);
    on(cx, handle, |window, cx| window.render_frame(cx));
    press(cx, handle, "down");
    assert_eq!(text(cx), last);
    let moved = selection(cx).start;
    assert!(at < moved && moved < last.len(), "{moved}");
}

#[gpui_kit::test]
fn 空の入力欄では上キー1回で履歴へ移る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-empty");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    press(cx, handle, "up");
    assert_eq!(text(cx), "old");
}

#[gpui_kit::test]
fn 変換中の上キーでは履歴を出さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-composing");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    compose(cx, handle, "か");
    press(cx, handle, "up");
    assert_eq!(text(cx), "か");
}

#[gpui_kit::test]
fn 前と次は_カーソルの行にかかわらず移り_入力欄にフォーカスを戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-buttons");
    setup(cx, &dir);
    copy(cx, "first");
    let handle = copy(cx, "second");
    type_in(cx, handle, "a\nb");
    set_selection(cx, 3..3);
    click(cx, handle, "draft-older");
    assert_eq!(text(cx), "second");
    assert!(input_focused(cx, handle));
    assert!(!disabled(cx, handle, "draft-newer"));
    // 前の履歴のキーも、行にかかわらず移る
    press(cx, handle, &primary("pageup"));
    assert_eq!(text(cx), "first");
    assert!(disabled(cx, handle, "draft-older"));
    press(cx, handle, &primary("pagedown"));
    click(cx, handle, "draft-newer");
    assert_eq!(text(cx), "a\nb");
    assert!(disabled(cx, handle, "draft-newer"));
}

#[gpui_kit::test]
fn 出した履歴を書き換えると_たどるのをやめる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-edit");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("pageup"));
    press(cx, handle, "end");
    type_in(cx, handle, "er");
    press(cx, handle, "down");
    assert_eq!(text(cx), "older");
    assert!(!cx.update(|cx| cx.global::<DraftState>().history.is_browsing()));
}

#[gpui_kit::test]
fn 新規で書きかけを履歴に入れて空にし_前で戻せる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-new");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("n"));
    assert_eq!(text(cx), "");
    assert!(input_focused(cx, handle));
    press(cx, handle, "up");
    assert_eq!(text(cx), "draft");
    // ボタンでも同じ
    click(cx, handle, "draft-new");
    assert_eq!(text(cx), "");
}

#[gpui_kit::test]
fn 履歴から削除で_その履歴を消して保存し_打っていた内容に戻る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-delete");
    setup(cx, &dir);
    copy(cx, "keep");
    let handle = copy(cx, "remove");
    assert!(disabled(cx, handle, "draft-delete"));
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("pageup"));
    click(cx, handle, "draft-delete");
    assert_eq!(text(cx), "draft");
    assert_eq!(history(cx), vec!["keep".to_string()]);
    // 起動し直しても出ない
    reload_history(cx);
    assert_eq!(history(cx), vec!["keep".to_string()]);
}

#[gpui_kit::test]
fn ピン留めを切り替えて保存し_印を出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-pin");
    setup(cx, &dir);
    copy(cx, "one");
    let handle = copy(cx, "two");
    assert!(disabled(cx, handle, "draft-pin"));
    press(cx, handle, &primary("pageup"));
    click(cx, handle, "draft-pin");
    assert!(cx.update(|cx| cx.global::<DraftState>().history.current_pinned()));
    assert_eq!(
        on(cx, handle, |window, _| window.find("draft-pin").checked()),
        Some(true)
    );
    // 検索の一覧にもピン留めの印を出す（印のある行が先頭に来る）
    press(cx, handle, &primary("r"));
    assert_eq!(palette(cx), Some(PaletteKind::History));
    assert_eq!(palette_labels(cx), ["two", "one"]);
    let view = view(cx);
    assert_eq!(
        cx.update(|cx| view.read(cx).palette_pins(cx)),
        [true, false]
    );
    // 件数を減らして読み直しても、ピン留めは残る
    configure(cx, |c| c.text_history_size = 1);
    reload_history(cx);
    assert!(history(cx).contains(&"two".to_string()));
}

#[gpui_kit::test]
fn 履歴を検索して選んだ履歴を出し_下キーで打っていた内容に戻る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-search");
    setup(cx, &dir);
    copy(cx, "apple");
    copy(cx, "banana");
    let handle = copy(cx, "cherry");
    assert!(exists(cx, handle, "draft-history-search"));
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("r"));
    assert_eq!(palette(cx), Some(PaletteKind::History));
    assert_eq!(palette_labels(cx), vec!["cherry", "banana", "apple"]);
    type_in(cx, handle, "ban");
    assert_eq!(palette_labels(cx), vec!["banana"]);
    press(cx, handle, "enter");
    assert_eq!(palette(cx), None);
    assert_eq!(text(cx), "banana");
    assert!(input_focused(cx, handle));
    press(cx, handle, "end");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(text(cx), "draft");
    // 当たる履歴がなければ、その旨を出す
    click(cx, handle, "draft-history-search");
    type_in(cx, handle, "zzz");
    let lang = lang(cx);
    assert_eq!(
        palette_status(cx),
        Some(Msg::HistoryNoMatch.text(lang).into())
    );
}

#[gpui_kit::test]
fn 多い履歴は少しずつ描き_下キーで端まで行くと続きを描く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-many");
    setup(cx, &dir);
    configure(cx, |c| c.text_history_size = 300);
    cx.update(|cx| {
        let history = &mut cx.global_mut::<DraftState>().history;
        for index in 0..250 {
            history.record(&format!("entry {index}"));
        }
    });
    let handle = open_text_window(cx);
    press(cx, handle, &primary("r"));
    assert_eq!(palette_labels(cx).len(), 100);
    on(cx, handle, |window, cx| {
        for _ in 0..99 {
            window.press("down", cx);
        }
    });
    assert_eq!(palette_labels(cx).len(), 200);
    // 絞り込みを変えたら、選んだ先頭の行が見えるよう、いちばん上へ戻す
    let view = view(cx);
    let offset =
        |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).palette_scroll(cx).offset().y);
    assert!(offset(cx) < px(0.));
    type_in(cx, handle, "entry");
    on(cx, handle, |window, cx| window.render_frame(cx));
    assert_eq!(offset(cx), px(0.));
}

#[gpui_kit::test]
fn 件数を0にすると_コピーしても覚えず_ファイルも消す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-zero");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    configure(cx, |c| c.text_history_size = 0);
    assert!(history(cx).is_empty());
    assert!(!exists(cx, handle, "draft-older"));
    assert!(saved_history(cx).is_empty());
    let handle = copy(cx, "new");
    press(cx, handle, "up");
    assert_eq!(text(cx), "");
}

#[gpui_kit::test]
fn 実行中に件数を減らすと_その場で古いものから忘れる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-history-shrink");
    setup(cx, &dir);
    copy(cx, "one");
    copy(cx, "two");
    copy(cx, "three");
    configure(cx, |c| c.text_history_size = 2);
    assert_eq!(history(cx), vec!["two".to_string(), "three".to_string()]);
}

// --- 定型文 ---

#[gpui_kit::test]
fn 定型文の一覧を出し_絞り込んでカーソルの位置に差し込み_取り消しで戻る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-insert");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![
            snippet("greeting", "Hello\nworld"),
            snippet("", "unnamed body"),
            Snippet {
                enabled: false,
                ..snippet("off", "hidden")
            },
        ]
    });
    let handle = open_text_window(cx);
    type_in(cx, handle, "ab");
    press(cx, handle, "left");
    press(cx, handle, &primary("k"));
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    // 切った定型文は出さない。名前が空なら本文の1行目を出す。末尾に登録の項目
    let labels = palette_labels(cx);
    assert_eq!(labels[..2], ["greeting".to_string(), "unnamed body".into()]);
    assert_eq!(labels.len(), 3);
    type_in(cx, handle, "gree");
    press(cx, handle, "enter");
    assert_eq!(palette(cx), None);
    assert_eq!(text(cx), "aHello\nworldb");
    assert_eq!(selection(cx), 12..12);
    assert!(input_focused(cx, handle));
    press(cx, handle, &primary("z"));
    assert_eq!(text(cx), "ab");
}

#[gpui_kit::test]
fn 範囲を選んでいたら置き換え_下キーで次を選ぶ(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-replace");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("a", "AAA"), snippet("b", "BBB")]
    });
    let handle = open_text_window(cx);
    type_in(cx, handle, "xyz");
    set_selection(cx, 1..2);
    click(cx, handle, "draft-snippets");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(text(cx), "xBBBz");
}

#[gpui_kit::test]
fn 絞り込みを変えたら先頭を選んだ状態に戻す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-filter");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("ab", "1"), snippet("ac", "2"), snippet("ad", "3")]
    });
    let handle = open_text_window(cx);
    press(cx, handle, &primary("k"));
    press(cx, handle, "down");
    press(cx, handle, "down");
    type_in(cx, handle, "a");
    press(cx, handle, "enter");
    assert_eq!(text(cx), "1");
}

#[gpui_kit::test]
fn 一覧はesc_もう一度のキー_外のクリックで閉じ_カーソルを戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-close");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "AAA")]);
    let handle = open_text_window(cx);
    type_in(cx, handle, "hello");
    set_selection(cx, 1..3);
    press(cx, handle, &primary("k"));
    press(cx, handle, "escape");
    assert_eq!(palette(cx), None);
    assert!(text_window(cx).is_some());
    assert_eq!(selection(cx), 1..3);
    assert!(input_focused(cx, handle));
    press(cx, handle, &primary("k"));
    press(cx, handle, &primary("k"));
    assert_eq!(palette(cx), None);
    press(cx, handle, &primary("k"));
    on(cx, handle, |window, cx| {
        window.click_at("palette-backdrop", point(px(4.), px(4.)), cx)
    });
    assert_eq!(palette(cx), None);
    assert_eq!(text(cx), "hello");
}

#[gpui_kit::test]
fn 一覧を出している間は_コピーのキーも_tab_も一覧の外へ効かない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-keys");
    let calls = setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "AAA")]);
    let handle = open_text_window(cx);
    type_in(cx, handle, "text");
    press(cx, handle, &primary("k"));
    press(cx, handle, &primary("enter"));
    press(cx, handle, "tab");
    press(cx, handle, "shift-tab");
    assert!(calls.borrow().copies.is_empty());
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(text(cx), "text");
    assert!(!input_focused(cx, handle));
}

#[gpui_kit::test]
fn 変換中の_enter_と_esc_では差し込みも閉じもしない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-ime");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("あ", "AAA")]);
    let handle = open_text_window(cx);
    press(cx, handle, &primary("k"));
    let view = view(cx);
    on(cx, handle, |window, cx| {
        let filter = view.read(cx).palette_filter(cx);
        compose_into(&filter, "あ", 0..0, window, cx);
        window.press("enter", cx);
    });
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(text(cx), "");
    on(cx, handle, |window, cx| window.press("escape", cx));
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(text(cx), "");
}

#[gpui_kit::test]
fn 一致する定型文がなければその旨を_定型文がなければ登録を促す文を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-empty");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    let lang = lang(cx);
    press(cx, handle, &primary("k"));
    let keys = config(cx, |c| c.text_window_keys.settings.clone());
    let empty = crate::palette::snippets_empty_message(
        &keys,
        mawok_core::draft_keys::Platform::current(),
        lang,
    );
    assert_eq!(palette_status(cx), Some(empty.clone()));
    // テキストが空なら登録の項目は出さない
    assert!(palette_labels(cx).is_empty());
    press(cx, handle, "escape");
    type_in(cx, handle, "body");
    press(cx, handle, &primary("k"));
    assert_eq!(palette_status(cx), Some(empty));
    assert_eq!(
        palette_labels(cx),
        vec![Msg::SnippetsRegisterDraft.text(lang).to_string()]
    );
    press(cx, handle, "escape");
    configure(cx, |c| c.snippets = vec![snippet("a", "AAA")]);
    press(cx, handle, &primary("k"));
    type_in(cx, handle, "zzz");
    assert_eq!(
        palette_status(cx),
        Some(Msg::SnippetsNoMatch.text(lang).into())
    );
}

#[gpui_kit::test]
fn 末尾の項目でテキストを登録して知らせ_同じ本文ならそう知らせる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-register");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    let lang = lang(cx);
    type_in(cx, handle, "my text");
    press(cx, handle, "left");
    press(cx, handle, &primary("k"));
    press(cx, handle, "enter");
    assert_eq!(
        config(cx, |c| c.snippets.clone()),
        vec![snippet("", "my text")]
    );
    assert_eq!(
        notice(cx),
        Some(Msg::DraftSnippetRegistered.text(lang).into())
    );
    // テキストとカーソルはそのまま
    assert_eq!(text(cx), "my text");
    assert_eq!(selection(cx), 6..6);
    press(cx, handle, &primary("k"));
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(config(cx, |c| c.snippets.len()), 1);
    assert_eq!(
        notice(cx),
        Some(Msg::DraftSnippetAlreadyRegistered.text(lang).into())
    );
    // 知らせは少したつと消える
    advance(cx, Duration::from_millis(3100));
    assert_eq!(notice(cx), None);
}

#[gpui_kit::test]
fn 選んだ範囲を_絞り込みに打った名前で登録する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-register-named");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("other", "x")]);
    let handle = open_text_window(cx);
    let lang = lang(cx);
    type_in(cx, handle, "hello world");
    set_selection(cx, 6..11);
    press(cx, handle, &primary("k"));
    type_in(cx, handle, "name");
    // 当たる定型文がなければ、その旨と登録の項目を出す
    assert_eq!(
        palette_status(cx),
        Some(Msg::SnippetsNoMatch.text(lang).into())
    );
    assert_eq!(
        palette_labels(cx),
        vec![Msg::SnippetsRegisterSelectionNamed.fmt(lang, &[("name", &"name")])]
    );
    press(cx, handle, "enter");
    assert_eq!(
        config(cx, |c| c.snippets.last().cloned()),
        Some(snippet("name", "world"))
    );
    assert_eq!(selection(cx), 6..11);
}

#[gpui_kit::test]
fn 一覧を出したまま隠れて出し直すと_入力欄から始まり知らせも消える(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-reshow");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "text");
    press(cx, handle, &primary("k"));
    press(cx, handle, "enter");
    assert!(notice(cx).is_some());
    press(cx, handle, &primary("k"));
    // 窓を閉じる（ほかのアプリに移って隠れたとき）
    let input = cx.update(|cx| cx.global::<DraftState>().input.clone().unwrap());
    on(cx, handle, |window, cx| {
        draft::hide(false, false, input, window, cx)
    });
    let handle = open_text_window(cx);
    assert_eq!(palette(cx), None);
    assert!(input_focused(cx, handle));
    assert_eq!(notice(cx), None);
}

#[gpui_kit::test]
fn 差し込むと履歴をたどるのをやめる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-browsing");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "AAA")]);
    let handle = copy(cx, "old");
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("pageup"));
    press(cx, handle, "end");
    press(cx, handle, &primary("k"));
    press(cx, handle, "enter");
    assert_eq!(text(cx), "oldAAA");
    assert!(!cx.update(|cx| cx.global::<DraftState>().history.is_browsing()));
}

#[gpui_kit::test]
fn 登録できなければエラーの帯で知らせる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-register-failed");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    // 設定の保存先を書けなくする
    let path = directory(cx);
    std::fs::remove_dir_all(&path).ok();
    std::fs::write(&path, "").unwrap();
    type_in(cx, handle, "text");
    press(cx, handle, &primary("k"));
    press(cx, handle, "enter");
    let lang = lang(cx);
    assert_eq!(
        error(cx).map(|(title, _)| title),
        Some(Msg::DraftSnippetRegisterFailed.text(lang).into())
    );
}

#[gpui_kit::test]
fn 表示言語が変わったら_前の言語の知らせとエラーを消す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-lang-change");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "text");
    press(cx, handle, &primary("k"));
    press(cx, handle, "enter");
    calls.borrow_mut().copy_error = Some("x".into());
    press(cx, handle, &primary("enter"));
    assert!(notice(cx).is_some());
    assert!(error(cx).is_some());
    let next = if lang(cx) == mawok_core::i18n::Lang::Ja {
        mawok_core::config::Language::En
    } else {
        mawok_core::config::Language::Ja
    };
    configure(cx, |c| c.language = next);
    assert_eq!(notice(cx), None);
    assert_eq!(error(cx), None);
}

// --- ファイル ---

#[gpui_kit::test]
fn 開くキーで選んだファイルをテキストにし_書きかけは履歴に入れ_先頭にカーソルを置く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-open-file");
    setup(cx, &dir);
    let file = dir.join("note.txt");
    std::fs::write(&file, "\u{feff}line1\r\nline2").unwrap();
    let handle = open_text_window(cx);
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("o"));
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    cx.run_until_parked();
    assert_eq!(text(cx), "line1\nline2");
    assert_eq!(selection(cx), 0..0);
    assert!(input_focused(cx, handle));
    assert_eq!(history(cx), vec!["draft".to_string()]);
    // ボタンでも開き、取り消したらテキストはそのまま
    click(cx, handle, "draft-open");
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(text(cx), "line1\nline2");
    assert!(input_focused(cx, handle));
    assert!(text_window(cx).is_some());
}

#[gpui_kit::test]
fn utf8_でないファイルは開けない旨を出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-open-file-invalid");
    setup(cx, &dir);
    let file = dir.join("binary.bin");
    std::fs::write(&file, [0xff, 0xfe, 0x00, 0xd8]).unwrap();
    let handle = open_text_window(cx);
    type_in(cx, handle, "keep");
    press(cx, handle, &primary("o"));
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    cx.run_until_parked();
    let lang = lang(cx);
    assert_eq!(text(cx), "keep");
    assert_eq!(
        error(cx).map(|(title, _)| title),
        Some(Msg::DraftOpenFailed.text(lang).into())
    );
}

#[gpui_kit::test]
fn 保存のキーでテキストを書き出し_ファイルの名前を知らせる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-save-file");
    setup(cx, &dir);
    let file = dir.join("saved.txt");
    let handle = open_text_window(cx);
    type_in(cx, handle, "a\nb");
    press(cx, handle, &primary("s"));
    let target = file.clone();
    cx.simulate_new_path_selection(move |_| Some(target));
    cx.run_until_parked();
    let written = std::fs::read(&file).unwrap();
    assert_eq!(written, mawok_core::draft_file::encode("a\nb"));
    let lang = lang(cx);
    assert_eq!(
        notice(cx),
        Some(Msg::DraftSaved.fmt(lang, &[("name", &"saved.txt")]))
    );
    assert_eq!(text(cx), "a\nb");
    assert!(input_focused(cx, handle));
}

// --- 置き換え辞書のハイライト ---

#[gpui_kit::test]
fn 置き換え辞書で書き換わる範囲をハイライトする(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-replacement-highlight");
    setup(cx, &dir);
    configure(cx, |c| c.replacements = vec![replacement("いう", "言う")]);
    let handle = open_text_window(cx);
    type_in(cx, handle, "こうい う、という");
    let view = view(cx);
    let ranges = cx.update(|cx| view.read(cx).highlight_ranges());
    let text = text(cx);
    assert_eq!(ranges.len(), 1);
    assert_eq!(&text[ranges[0].0.clone()], "いう");
    assert_eq!(ranges[0].1, "言う");
    // 変換中は求めない
    compose(cx, handle, "か");
    let ranges = cx.update(|cx| view.read(cx).highlight_ranges());
    assert!(ranges.is_empty());
}

#[gpui_kit::test]
fn ほかのデバイスの履歴が替わった知らせで読み直す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-merge");
    setup(cx, &dir);
    copy(cx, "mine");
    let folder = directory(cx);
    std::fs::write(
        mawok_core::history_store::path_in(&folder, "fedcba9876543210"),
        r#"{"version":1,"entries":[{"text":"other","at":1}],"cleared_at":0}"#,
    )
    .unwrap();
    cx.update(crate::history_file::merge_from_other_devices);
    cx.run_until_parked();
    let entries = history(cx);
    assert!(entries.contains(&"other".to_string()), "{entries:?}");
    assert!(entries.contains(&"mine".to_string()), "{entries:?}");
}

#[gpui_kit::test]
fn 整えると空になるコピーは覚えない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-empty-copy");
    let calls = setup(cx, &dir);
    configure(cx, |c| c.trim_trailing_whitespace = true);
    copy(cx, "   ");
    assert!(calls.borrow().copies.is_empty());
    assert!(history(cx).is_empty());
}

// --- 右上のメニュー ---

fn menu_shown(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    exists(cx, handle, "popup-menu")
}

/// 右上のメニューを開き、項目を押す
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, item: Msg) {
    let item = item.text(lang(cx));
    click(cx, handle, "draft-menu");
    choose_menu_item(cx, handle, item);
}

#[gpui_kit::test]
fn メニューを開いている間のキーはメニューが受け_esc_はメニューだけを閉じる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-menu-escape");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    activate(cx, handle);
    type_in(cx, handle, "kept");
    click(cx, handle, "draft-menu");
    assert!(menu_shown(cx, handle));
    // 開いている間に非表示にならないことは、メニューを OS の窓で出すので、OS ごとの e2e で見る
    press(cx, handle, &primary("enter"));
    assert_eq!(text_window(cx), Some(handle));
    assert_eq!(text(cx), "kept");
    assert!(menu_shown(cx, handle));
    // Tab で入力欄へ抜けると、Esc がメニューに届かなくなる
    for key in ["tab", "shift-tab"] {
        press(cx, handle, key);
        assert!(!input_focused(cx, handle));
    }
    press(cx, handle, "escape");
    assert!(!menu_shown(cx, handle));
    assert_eq!(text_window(cx), Some(handle));
    assert_eq!(calls.borrow().returns, 0);
    // 続きを書け、次の Esc では隠れる
    assert!(input_focused(cx, handle));
    type_in(cx, handle, "!");
    assert_eq!(text(cx), "kept!");
    press(cx, handle, "escape");
    assert_eq!(text_window(cx), None);
}

#[gpui_kit::test]
fn メニューの設定は_テキストウィンドウを出したまま設定を開く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-menu-settings");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    activate(cx, handle);
    type_in(cx, handle, "kept");
    choose(cx, handle, Msg::DraftMenuSettings);
    assert!(settings_shown(cx));
    assert!(!menu_shown(cx, handle));
    // 開いているときに選んでも、閉じない
    choose(cx, handle, Msg::DraftMenuSettings);
    assert!(settings_shown(cx));
    lose_focus(cx, handle);
    assert_eq!(text_window(cx), Some(handle));
    assert_eq!(text(cx), "kept");
}

#[gpui_kit::test]
fn メニューから使い方を開いても_書きかけを残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-menu-manual");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    activate(cx, handle);
    type_in(cx, handle, "kept");
    choose(cx, handle, Msg::DraftMenuManual);
    assert!(cx.update(|cx| cx.global::<crate::windows::Windows>().manual.is_some()));
    assert_eq!(text(cx), "kept");
    // 使い方の窓へ移って隠れても、次に出したときに続きを書ける
    lose_focus(cx, handle);
    assert_eq!(text_window(cx), None);
    open_text_window(cx);
    assert_eq!(text(cx), "kept");
}

#[gpui_kit::test]
fn メニューから終了すると_書きかけを履歴に残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-menu-quit");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "unfinished");
    assert!(!calls.borrow().effects.contains(&"quit".to_owned()));
    choose(cx, handle, Msg::DraftMenuQuit);
    assert!(calls.borrow().effects.contains(&"quit".to_owned()));
    assert_eq!(saved_history(cx), ["unfinished"]);
}

#[gpui_kit::test]
fn コピーした後に履歴を消して終了しても_コピーした文を履歴に戻さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-quit-after-copy");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    type_in(cx, handle, "copied");
    press(cx, handle, &primary("enter"));
    assert_eq!(saved_history(cx), ["copied"]);
    cx.update(crate::history_file::clear);
    cx.update(crate::windows::quit);
    cx.run_until_parked();
    assert!(saved_history(cx).is_empty());
}

#[gpui_kit::test]
fn 変換中にメニューを開くと_未確定の文字を入力欄に残す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-menu-ime");
    setup(cx, &dir);
    // 前面にしない。前面にすると、フォーカスが外れたときに部品の側も変換を終え、メニューの側の処理を見られない
    let handle = open_text_window(cx);
    compose(cx, handle, "にほん");
    click(cx, handle, "draft-menu");
    press(cx, handle, "escape");
    assert_eq!(text_window(cx), Some(handle));
    assert_eq!(text(cx), "にほん");
    on(cx, handle, |_, cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        assert!(!input.read(cx).is_composing());
    });
}

#[gpui_kit::test]
fn メニューを開いたままボタンを出さない設定にしても_続きを書けて_esc_で隠せる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-menu-buttons-off");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    click(cx, handle, "draft-menu");
    configure(cx, |c| c.show_text_window_buttons = false);
    assert!(!menu_shown(cx, handle));
    assert!(input_focused(cx, handle));
    type_in(cx, handle, "kept");
    assert_eq!(text(cx), "kept");
    press(cx, handle, "escape");
    assert_eq!(text_window(cx), None);
}
