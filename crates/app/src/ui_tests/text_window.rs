//! テキストウィンドウの画面のテスト。
use std::time::Duration;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, ElementInputHandler, Entity, Focusable as _, TestAppContext,
    Window, WindowBackgroundAppearance, point, px,
    test::{TestEventExt, TestInput, TestWindowExt},
};
use mawok_core::{config::Snippet, messages::Msg, test_support::TempDir, text::Replacement};

use super::setup;
use crate::{
    draft::{self, DraftState},
    draft_view::DraftView,
    palette::PaletteKind,
    settings::{self, Settings},
};

/// OS の主な修飾キー（macOS は Cmd、ほかは Ctrl）を付けたキー
fn primary(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
}

fn lang(cx: &mut TestAppContext) -> mawok_core::i18n::Lang {
    cx.update(|cx| settings::lang(cx))
}

/// テキストウィンドウを出す
fn open(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(draft::toggle);
    cx.run_until_parked();
    cx.update(|cx| cx.global::<DraftState>().window.expect("window opened"))
}

fn on<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    let result = cx
        .update_window(handle, |_, window, cx| f(window, cx))
        .unwrap();
    cx.run_until_parked();
    result
}

fn view(cx: &mut TestAppContext) -> Entity<DraftView> {
    cx.update(|cx| {
        cx.global::<DraftState>()
            .view
            .clone()
            .and_then(|view| view.upgrade())
            .expect("text window is shown")
    })
}

fn value(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        cx.global::<DraftState>()
            .input
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .to_string()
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

fn configure(cx: &mut TestAppContext, change: impl FnOnce(&mut mawok_core::config::Config)) {
    cx.update(|cx| settings::update(cx, change).unwrap());
    cx.run_until_parked();
}

fn config<R>(cx: &mut TestAppContext, read: impl FnOnce(&mawok_core::config::Config) -> R) -> R {
    cx.update(|cx| read(&cx.global::<Settings>().config))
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

fn history(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| cx.global::<DraftState>().history.entries())
}

/// 書いてコピーのキーで隠し、出し直す。履歴に1件足すのに使う
fn copy(cx: &mut TestAppContext, text: &str) -> AnyWindowHandle {
    let handle = cx
        .update(|cx| cx.global::<DraftState>().window)
        .unwrap_or_else(|| open(cx));
    type_in(cx, handle, text);
    press(cx, handle, &primary("enter"));
    open(cx)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    on(cx, handle, |window, cx| window.press(key, cx));
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    on(cx, handle, |window, cx| window.input(text, cx));
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) {
    on(cx, handle, |window, cx| window.click(id, cx));
}

fn compose(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    on(cx, handle, |window, cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        let handler = ElementInputHandler::new(window.bounds(), input.clone());
        TestInput::new(handler, window).compose_text(None, text, Some(0..0), cx);
        assert!(input.read(cx).is_composing());
    });
}

fn exists(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> bool {
    on(cx, handle, |window, _| window.try_find(id).is_some())
}

fn disabled(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> bool {
    on(cx, handle, |window, _| {
        window.find(id).disabled() == Some(true)
    })
}

fn snippet(name: &str, body: &str) -> Snippet {
    Snippet {
        name: name.into(),
        body: body.into(),
        enabled: true,
    }
}

// --- 文字の大きさ ---

#[gpui_kit::test]
fn 文字の大きさのキーで変えて保存し_端では変えない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-font-size-keys");
    setup(cx, &dir);
    let handle = open(cx);
    press(cx, handle, &primary("="));
    assert_eq!(config(cx, |c| c.text_font_size), 17);
    // 保存したファイルから読み直しても同じ
    let paths = crate::paths::Paths {
        config: dir.join("config"),
        local_data: dir.join("local"),
        logs: dir.join("logs"),
    };
    let saved = Settings::load(&paths).config.text_font_size;
    assert_eq!(saved, 17);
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
    assert_eq!(value(cx), "");
}

#[gpui_kit::test]
fn マウスを動かすと文字の大きさのボタンが出て_キーや2秒で消える(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-font-size-buttons");
    setup(cx, &dir);
    let handle = open(cx);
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
    cx.executor().advance_clock(Duration::from_millis(2100));
    cx.run_until_parked();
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
fn 背景の透過をキーとボタンで切り替えて保存する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-transparent");
    setup(cx, &dir);
    let handle = open(cx);
    let appearance = |cx: &mut TestAppContext| cx.update(|cx| draft::background_appearance(cx));
    let pressed = |cx: &mut TestAppContext| {
        on(cx, handle, |window, cx| {
            window.render_frame(cx);
            window.find("draft-transparent").checked()
        })
    };
    // 既定は不透明
    assert_eq!(appearance(cx), WindowBackgroundAppearance::Opaque);
    assert_eq!(pressed(cx), Some(false));
    type_in(cx, handle, "a");
    press(cx, handle, &primary("shift-o"));
    assert!(config(cx, |c| c.text_window_transparent));
    assert_eq!(appearance(cx), WindowBackgroundAppearance::Transparent);
    assert_eq!(pressed(cx), Some(true));
    let paths = crate::paths::Paths {
        config: dir.join("config"),
        local_data: dir.join("local"),
        logs: dir.join("logs"),
    };
    assert!(Settings::load(&paths).config.text_window_transparent);
    // 書きかけとフォーカスはそのまま。ボタンでも戻せる
    click(cx, handle, "draft-transparent");
    assert!(!config(cx, |c| c.text_window_transparent));
    assert_eq!(appearance(cx), WindowBackgroundAppearance::Opaque);
    assert!(input_focused(cx, handle));
    assert_eq!(value(cx), "a");
    // 不透明度を 100% にしたら、透過がオンでも透ける窓にしない
    configure(cx, |c| {
        c.text_window_transparent = true;
        c.text_window_opacity = 100;
    });
    assert_eq!(appearance(cx), WindowBackgroundAppearance::Opaque);
}

/// 窓の全体を塗る色の濃さのうち、いちばん濃いもの。背後がどれだけ隠れるかを表す
fn background_alpha(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        let size = window.viewport_size();
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|quad| {
                quad.bounds.size.width.0 >= f32::from(size.width) * scale * 0.9
                    && quad.bounds.size.height.0 >= f32::from(size.height) * scale * 0.5
            })
            .filter_map(|quad| quad.background.as_solid())
            .map(|color| color.a)
            .fold(0., f32::max)
    })
}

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
            c.text_window_transparent = false;
            c.text_window_opacity = 40;
        });
        let handle = cx
            .update(|cx| cx.global::<DraftState>().window)
            .unwrap_or_else(|| open(cx));
        assert_eq!(background_alpha(cx, handle), 1., "{theme:?}");
        configure(cx, |c| c.text_window_transparent = true);
        let alpha = background_alpha(cx, handle);
        assert!((alpha - 0.4).abs() < 0.01, "{theme:?}: {alpha}");
    }
}

// --- 案内・ボタン ---

#[gpui_kit::test]
fn 空の入力欄の案内にデスクトップのキーを出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-guidance-desktop-hotkey");
    let calls = setup(cx, &dir);
    {
        let mut calls = calls.borrow_mut();
        calls.hotkey_by_desktop = true;
        calls.desktop_hotkey = Some(crate::hooks::DesktopHotkey {
            trigger: "Ctrl+Shift+Space".into(),
            keys: Some("CommandOrControl+Shift+Space".into()),
            configurable: true,
        });
    }
    let handle = open(cx);
    let key = mawok_core::ui::keys::format_keys(
        "CommandOrControl+Shift+Space",
        mawok_core::draft_keys::Platform::current(),
    );
    let shown = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        gpui_kit::base::test_support::texts(window)
            .into_iter()
            .map(|text| text.text().to_owned())
            .collect::<Vec<_>>()
    });
    assert!(shown.iter().any(|text| text.contains(&key)), "{shown:?}");
}

#[gpui_kit::test]
fn 空の入力欄に案内を出し_打つと消え_空にすると戻る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-guidance");
    setup(cx, &dir);
    let handle = open(cx);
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
    let handle = open(cx);
    for id in [
        "draft-snippets",
        "draft-settings",
        "draft-copy",
        "draft-new",
    ] {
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
    let handle = open(cx);
    assert!(exists(cx, handle, "draft-older"));
    assert!(!disabled(cx, handle, "draft-older"));
    assert!(disabled(cx, handle, "draft-newer"));
    // 設定でオフにすると、上下どちらの列も出さない
    configure(cx, |c| c.show_text_window_buttons = false);
    for id in ["draft-older", "draft-snippets", "draft-copy", "draft-new"] {
        assert!(!exists(cx, handle, id), "{id}");
    }
}

#[gpui_kit::test]
fn コピーできなければエラーの帯を出して下書きとフォーカスを残す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-copy-failed");
    let calls = setup(cx, &dir);
    calls.borrow_mut().copy_error = Some("os error: access denied".into());
    let handle = open(cx);
    type_in(cx, handle, "keep");
    click(cx, handle, "draft-copy");
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
    assert_eq!(value(cx), "keep");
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
    let handle = open(cx);
    cx.update(|cx| cx.global_mut::<DraftState>().file_dialog_open = true);
    press(cx, handle, "escape");
    open(cx);
    assert!(!cx.update(|cx| cx.global::<DraftState>().file_dialog_open));
}

#[gpui_kit::test]
fn tab_はタブ文字を入れ_フォーカスを入力欄に残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-tab");
    setup(cx, &dir);
    let handle = open(cx);
    type_in(cx, handle, "a");
    press(cx, handle, "tab");
    type_in(cx, handle, "b");
    assert_eq!(value(cx), "a\tb");
    assert!(input_focused(cx, handle));
}

#[gpui_kit::test]
fn 設定で変えたキーでコピーし_元のキーではコピーしない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-custom-copy-key");
    let calls = setup(cx, &dir);
    configure(cx, |c| c.text_window_keys.copy = "Alt+KeyC".into());
    let handle = open(cx);
    type_in(cx, handle, "x");
    press(cx, handle, &primary("enter"));
    assert!(calls.borrow().copies.is_empty());
    press(cx, handle, "alt-c");
    assert_eq!(calls.borrow().copies[0].0, "x");
}

#[gpui_kit::test]
fn 今は使えない操作のキーでは何もしない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-unusable-key");
    setup(cx, &dir);
    let handle = open(cx);
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("alt-up"));
    // 履歴が空なら検索の一覧も開かない
    press(cx, handle, &primary("r"));
    assert_eq!(value(cx), "draft");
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
    assert_eq!(value(cx), "second");
    // 古い方へ出したときは先頭にカーソルを置き、続けて上キーで移れる
    assert_eq!(selection(cx), 0..0);
    press(cx, handle, "up");
    assert_eq!(value(cx), "first");
    // 末尾でない所の下キーは、まず末尾へ移る
    press(cx, handle, "down");
    assert_eq!(value(cx), "first");
    assert_eq!(selection(cx), 5..5);
    press(cx, handle, "down");
    assert_eq!(value(cx), "second");
    // 新しい方へ戻したときは末尾にカーソルを置く
    assert_eq!(selection(cx), 6..6);
    press(cx, handle, "down");
    assert_eq!(value(cx), "draft");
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
    assert_eq!(value(cx), "ab\ncd");
    // 1行目の途中は先頭へ移り、もう一度で履歴を出す
    set_selection(cx, 1..1);
    press(cx, handle, "up");
    assert_eq!(value(cx), "ab\ncd");
    assert_eq!(selection(cx), 0..0);
    press(cx, handle, "up");
    assert_eq!(value(cx), "old");
    // 最終行の途中の下キーは末尾へ移り、もう一度で戻る
    press(cx, handle, "down");
    assert_eq!(value(cx), "old");
    assert_eq!(selection(cx), 3..3);
    press(cx, handle, "down");
    assert_eq!(value(cx), "ab\ncd");
}

#[gpui_kit::test]
fn 空の入力欄では上キー1回で履歴へ移る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-empty");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    press(cx, handle, "up");
    assert_eq!(value(cx), "old");
}

#[gpui_kit::test]
fn 変換中の上キーでは履歴を出さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-composing");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    compose(cx, handle, "か");
    press(cx, handle, "up");
    assert_eq!(value(cx), "か");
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
    assert_eq!(value(cx), "second");
    assert!(input_focused(cx, handle));
    assert!(!disabled(cx, handle, "draft-newer"));
    // 前の履歴のキーも、行にかかわらず移る
    press(cx, handle, &primary("alt-up"));
    assert_eq!(value(cx), "first");
    assert!(disabled(cx, handle, "draft-older"));
    press(cx, handle, &primary("alt-down"));
    click(cx, handle, "draft-newer");
    assert_eq!(value(cx), "a\nb");
    assert!(disabled(cx, handle, "draft-newer"));
}

#[gpui_kit::test]
fn 出した履歴を書き換えると_たどるのをやめる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-history-edit");
    setup(cx, &dir);
    let handle = copy(cx, "old");
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("alt-up"));
    press(cx, handle, "end");
    type_in(cx, handle, "er");
    press(cx, handle, "down");
    assert_eq!(value(cx), "older");
    assert!(!cx.update(|cx| cx.global::<DraftState>().history.is_browsing()));
}

#[gpui_kit::test]
fn 新規で書きかけを履歴に入れて空にし_前で戻せる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-new");
    setup(cx, &dir);
    let handle = open(cx);
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("n"));
    assert_eq!(value(cx), "");
    assert!(input_focused(cx, handle));
    press(cx, handle, "up");
    assert_eq!(value(cx), "draft");
    // ボタンでも同じ
    click(cx, handle, "draft-new");
    assert_eq!(value(cx), "");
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
    press(cx, handle, &primary("alt-up"));
    click(cx, handle, "draft-delete");
    assert_eq!(value(cx), "draft");
    assert_eq!(history(cx), vec!["keep".to_string()]);
    // 起動し直しても出ない
    let size = config(cx, |c| c.text_history_size);
    cx.update(|cx| {
        cx.global_mut::<DraftState>().history =
            mawok_core::ui::history::DraftHistory::new(size as usize);
        crate::history_file::start(cx);
    });
    assert_eq!(history(cx), vec!["keep".to_string()]);
}

#[gpui_kit::test]
fn ピン留めを切り替えて保存し_印を出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-pin");
    setup(cx, &dir);
    copy(cx, "one");
    let handle = copy(cx, "two");
    assert!(disabled(cx, handle, "draft-pin"));
    press(cx, handle, &primary("alt-up"));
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
    let size = config(cx, |c| c.text_history_size);
    cx.update(|cx| {
        cx.global_mut::<DraftState>().history =
            mawok_core::ui::history::DraftHistory::new(size as usize);
        crate::history_file::start(cx);
    });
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
    assert_eq!(value(cx), "banana");
    assert!(input_focused(cx, handle));
    press(cx, handle, "end");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(value(cx), "draft");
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
    let handle = open(cx);
    press(cx, handle, &primary("r"));
    assert_eq!(palette_labels(cx).len(), 100);
    on(cx, handle, |window, cx| {
        for _ in 0..99 {
            window.press("down", cx);
        }
    });
    assert_eq!(palette_labels(cx).len(), 200);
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
    let saved = cx.update(|cx| {
        let settings = cx.global::<Settings>();
        let path = mawok_core::history_store::path_in(&settings.directory, &settings.device.id);
        mawok_core::history_store::load_merged(&path)
    });
    assert!(saved.is_ok_and(|history| history.entries.is_empty()));
    let handle = copy(cx, "new");
    press(cx, handle, "up");
    assert_eq!(value(cx), "");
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
    let handle = open(cx);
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
    assert_eq!(value(cx), "aHello\nworldb");
    assert_eq!(selection(cx), 12..12);
    assert!(input_focused(cx, handle));
    press(cx, handle, &primary("z"));
    assert_eq!(value(cx), "ab");
}

#[gpui_kit::test]
fn 範囲を選んでいたら置き換え_下キーで次を選ぶ(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-replace");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("a", "AAA"), snippet("b", "BBB")]
    });
    let handle = open(cx);
    type_in(cx, handle, "xyz");
    set_selection(cx, 1..2);
    click(cx, handle, "draft-snippets");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(value(cx), "xBBBz");
}

#[gpui_kit::test]
fn 絞り込みを変えたら先頭を選んだ状態に戻す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-filter");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("ab", "1"), snippet("ac", "2"), snippet("ad", "3")]
    });
    let handle = open(cx);
    press(cx, handle, &primary("k"));
    press(cx, handle, "down");
    press(cx, handle, "down");
    type_in(cx, handle, "a");
    press(cx, handle, "enter");
    assert_eq!(value(cx), "1");
}

#[gpui_kit::test]
fn 一覧はesc_もう一度のキー_外のクリックで閉じ_カーソルを戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-close");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "AAA")]);
    let handle = open(cx);
    type_in(cx, handle, "hello");
    set_selection(cx, 1..3);
    press(cx, handle, &primary("k"));
    press(cx, handle, "escape");
    assert_eq!(palette(cx), None);
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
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
    assert_eq!(value(cx), "hello");
}

#[gpui_kit::test]
fn 一覧を出している間は_コピーのキーも_tab_も一覧の外へ効かない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-keys");
    let calls = setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "AAA")]);
    let handle = open(cx);
    type_in(cx, handle, "text");
    press(cx, handle, &primary("k"));
    press(cx, handle, &primary("enter"));
    press(cx, handle, "tab");
    press(cx, handle, "shift-tab");
    assert!(calls.borrow().copies.is_empty());
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(value(cx), "text");
    assert!(!input_focused(cx, handle));
}

#[gpui_kit::test]
fn 変換中の_enter_と_esc_では差し込みも閉じもしない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-ime");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("あ", "AAA")]);
    let handle = open(cx);
    press(cx, handle, &primary("k"));
    let view = view(cx);
    on(cx, handle, |window, cx| {
        let filter = view.read(cx).palette_filter(cx);
        let handler = ElementInputHandler::new(window.bounds(), filter.clone());
        TestInput::new(handler, window).compose_text(None, "あ", Some(0..0), cx);
        window.press("enter", cx);
    });
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(value(cx), "");
    on(cx, handle, |window, cx| window.press("escape", cx));
    assert_eq!(palette(cx), Some(PaletteKind::Snippets));
    assert_eq!(value(cx), "");
}

#[gpui_kit::test]
fn 一致する定型文がなければその旨を_定型文がなければ登録を促す文を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-empty");
    setup(cx, &dir);
    let handle = open(cx);
    let lang = lang(cx);
    press(cx, handle, &primary("k"));
    let keys = config(cx, |c| c.text_window_keys.settings.clone());
    let empty = crate::palette::snippets_empty_message(
        &keys,
        mawok_core::draft_keys::Platform::current(),
        lang,
    );
    assert_eq!(palette_status(cx), Some(empty.clone()));
    // 下書きが空なら登録の項目は出さない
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
fn 末尾の項目で下書きを登録して知らせ_同じ本文ならそう知らせる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-snippets-register");
    setup(cx, &dir);
    let handle = open(cx);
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
    // 下書きとカーソルはそのまま
    assert_eq!(value(cx), "my text");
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
    cx.executor().advance_clock(Duration::from_millis(3100));
    cx.run_until_parked();
    assert_eq!(notice(cx), None);
}

#[gpui_kit::test]
fn 選んだ範囲を_絞り込みに打った名前で登録する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-register-named");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("other", "x")]);
    let handle = open(cx);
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
    let handle = open(cx);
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
    let handle = open(cx);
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
    press(cx, handle, &primary("alt-up"));
    press(cx, handle, "end");
    press(cx, handle, &primary("k"));
    press(cx, handle, "enter");
    assert_eq!(value(cx), "oldAAA");
    assert!(!cx.update(|cx| cx.global::<DraftState>().history.is_browsing()));
}

#[gpui_kit::test]
fn 登録できなければエラーの帯で知らせる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-snippets-register-failed");
    setup(cx, &dir);
    let handle = open(cx);
    // 設定の保存先を書けなくする
    let path = cx.update(|cx| cx.global::<Settings>().directory.clone());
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
    let handle = open(cx);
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
    let handle = open(cx);
    type_in(cx, handle, "draft");
    press(cx, handle, &primary("o"));
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    cx.run_until_parked();
    assert_eq!(value(cx), "line1\nline2");
    assert_eq!(selection(cx), 0..0);
    assert!(input_focused(cx, handle));
    assert_eq!(history(cx), vec!["draft".to_string()]);
    // ボタンでも開き、取り消したらテキストはそのまま
    click(cx, handle, "draft-open");
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(value(cx), "line1\nline2");
    assert!(input_focused(cx, handle));
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
}

#[gpui_kit::test]
fn utf8_でないファイルは開けない旨を出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-open-file-invalid");
    setup(cx, &dir);
    let file = dir.join("binary.bin");
    std::fs::write(&file, [0xff, 0xfe, 0x00, 0xd8]).unwrap();
    let handle = open(cx);
    type_in(cx, handle, "keep");
    press(cx, handle, &primary("o"));
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    cx.run_until_parked();
    let lang = lang(cx);
    assert_eq!(value(cx), "keep");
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
    let handle = open(cx);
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
    assert_eq!(value(cx), "a\nb");
    assert!(input_focused(cx, handle));
}

// --- 置き換え辞書のハイライト ---

#[gpui_kit::test]
fn 置き換え辞書で書き換わる範囲をハイライトする(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-replacement-highlight");
    setup(cx, &dir);
    configure(cx, |c| {
        c.replacements = vec![Replacement {
            from: "いう".into(),
            to: "言う".into(),
            enabled: true,
        }]
    });
    let handle = open(cx);
    type_in(cx, handle, "こうい う、という");
    let view = view(cx);
    let ranges = cx.update(|cx| view.read(cx).highlight_ranges());
    let text = value(cx);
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
    let folder = cx.update(|cx| cx.global::<Settings>().directory.clone());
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
