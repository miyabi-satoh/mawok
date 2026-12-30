//! 設定の窓の画面のテスト。
use gpui_kit::{
    AnyWindowHandle, App, Entity, Focusable as _, TestAppContext, component::slider::SliderEvent,
    point, px, test::TestWindowExt,
};
use mawok_core::{
    config::{Config, Language},
    draft_keys::DraftAction,
    i18n::Lang,
    messages::Msg,
    test_support::TempDir,
    text::{PunctuationStyle, WidthStyle},
};

use super::{
    activate, choose_menu_item, click, config, configure, copy, desktop_hotkey, directory, exists,
    lang, menu_item, on, open_settings, painted_alpha, press, primary, replacement, resize, saved,
    settings_shown, setup, snapshot, snippet, tab_to, text, text_window, texts, toggle,
};
use crate::{
    draft::DraftState,
    settings::{self, Settings},
    settings_window::{Category, SettingsView},
    windows,
};

/// 設定の窓を開く
fn open(cx: &mut TestAppContext) -> AnyWindowHandle {
    let handle = open_settings(cx);
    // 長い分類も、スクロールせずに全部の行を押せる高さにする
    resize(cx, handle, (900., 4000.));
    // 欄から離れた知らせは、前面の窓でだけ届く
    activate(cx, handle);
    handle
}

fn view(cx: &mut TestAppContext) -> Entity<SettingsView> {
    cx.update(|cx| windows::settings_view(cx).expect("settings window is open"))
}

fn shows(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) -> bool {
    texts(cx, handle).iter().any(|shown| shown == text)
}

/// テキストウィンドウで、定型文か履歴の一覧を開いているか
fn palette_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        let view = cx.global::<DraftState>().view.clone();
        let view = view.and_then(|view| view.upgrade());
        view.is_some_and(|view| view.read(cx).palette_kind(cx).is_some())
    })
}

/// 確認のダイアログの題。gpui-kit が題を描くので、読み上げの名前で見る
fn asks(cx: &mut TestAppContext, handle: AnyWindowHandle, title: &str) -> bool {
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .any(|element| element.label() == Some(title))
    })
}

/// 既定から変えた印を付けた行
fn modified_rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window
            .find_all("modified")
            .into_iter()
            .filter_map(|mark| {
                let path = mark.path();
                path.get(path.len().checked_sub(2)?)
                    .map(|id| id.to_string())
            })
            .collect()
    })
}

/// 欄にフォーカスを移して打つ
fn type_into(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    input: impl FnOnce(&SettingsView, &App) -> gpui_kit::FocusHandle,
    text: &str,
) {
    let view = view(cx);
    on(cx, handle, |window, cx| {
        let focus = input(view.read(cx), cx);
        window.focus(&focus, cx);
        window.input(text, cx);
    });
}

/// 欄の中身を全部消す。利用者が消したときと同じく、空になった変更を欄から送らせる
fn clear(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    input: impl FnOnce(&SettingsView) -> Field,
) {
    let view = view(cx);
    on(cx, handle, |window, cx| {
        let focus = match input(view.read(cx)) {
            Field::Line(input) => {
                input.update(cx, |input, cx| input.set_value("x", window, cx));
                input.read(cx).focus_handle(cx)
            }
            Field::Area(input) => {
                input.update(cx, |input, cx| input.set_value("x", window, cx));
                input.read(cx).focus_handle(cx)
            }
        };
        window.focus(&focus, cx);
        window.press("end", cx);
        window.press("backspace", cx);
    });
}

enum Field {
    Line(Entity<gpui_kit::component::input::InputState>),
    Area(Entity<gpui_kit::component::input::TextareaState>),
}

/// フォーカスを欄から外す（カテゴリーの見出しなど、欄でない所へ）
fn blur(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    on(cx, handle, |window, cx| {
        window.blur(cx);
        window.render_frame(cx);
    });
}

fn value(cx: &mut TestAppContext, input: impl FnOnce(&SettingsView, &App) -> String) -> String {
    let view = view(cx);
    cx.update(|cx| input(view.read(cx), cx))
}

// --- サイドバーと窓 ---

#[gpui_kit::test]
fn 開くと一般を選んだ状態で_その分類の項目だけを出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-open");
    setup(cx, &dir);
    let handle = open(cx);
    let lang = lang(cx);
    assert_eq!(
        snapshot(cx, handle, "category-general").selected(),
        Some(true)
    );
    assert_eq!(
        snapshot(cx, handle, "category-keys").selected(),
        Some(false)
    );
    assert!(shows(cx, handle, Msg::SettingsAutostart.text(lang)));
    assert!(!shows(cx, handle, Msg::SettingsHotkey.text(lang)));
    assert!(!exists(cx, handle, "hotkey-button"));
}

#[gpui_kit::test]
fn 分類を選ぶと_その分類の項目に切り替える(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-category");
    setup(cx, &dir);
    let handle = open(cx);
    let lang = lang(cx);
    for (id, label, item) in [
        ("keys", Msg::SettingsCategoryKeys, "hotkey-button"),
        ("draft", Msg::SettingsCategoryDraft, "input-guidance"),
        ("copy", Msg::SettingsCategoryCopy, "replacements-add"),
        ("snippets", Msg::SettingsCategorySnippets, "snippets-add"),
        ("about", Msg::SettingsCategoryAbout, "about-header"),
        ("general", Msg::SettingsCategoryGeneral, "autostart"),
    ] {
        click(cx, handle, id);
        assert_eq!(
            snapshot(cx, handle, format!("category-{id}")).selected(),
            Some(true),
            "{id}"
        );
        assert!(shows(cx, handle, label.text(lang)), "{id}");
        assert!(exists(cx, handle, item), "{id}");
    }
}

#[gpui_kit::test]
fn 分類を選ぶと_前の分類でスクロールした位置を持ち越さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-category-scroll");
    setup(cx, &dir);
    let handle = open(cx);
    // どの分類も入りきらない高さにする
    resize(cx, handle, (900., 200.));
    let view = view(cx);
    let offset =
        |cx: &mut TestAppContext| view.read_with(cx, |view, _| f32::from(view.scroll.offset().y));
    view.update(cx, |view, cx| {
        view.scroll.set_offset(point(px(0.), px(-100.)));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(offset(cx), -100.);
    click(cx, handle, "category-keys");
    assert_eq!(offset(cx), 0.);
}

#[gpui_kit::test]
fn トレイの知らせから分類を頼まれたら_その分類に切り替える(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-requested");
    setup(cx, &dir);
    let handle = open(cx);
    cx.update(|cx| windows::open_settings(cx, Some(windows::SettingsCategory::Keys)));
    cx.run_until_parked();
    assert_eq!(snapshot(cx, handle, "category-keys").selected(), Some(true));
    // 2つ目の窓は開かない
    assert_eq!(cx.update(|cx| windows::settings_window(cx)), Some(handle));
}

#[gpui_kit::test]
fn 記録中でないときの_esc_は設定の窓を閉じる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-escape");
    setup(cx, &dir);
    let handle = open(cx);
    press(cx, handle, "escape");
    assert!(!settings_shown(cx));
    // 閉じるキー（Cmd+W・Ctrl+W）でも閉じる
    let handle = open(cx);
    press(cx, handle, &primary("w"));
    assert!(!settings_shown(cx));
}

#[gpui_kit::test]
fn 表示言語を切り替えると_その場で文言が変わる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-language");
    setup(cx, &dir);
    configure(cx, |c| c.language = mawok_core::config::Language::Ja);
    let handle = open(cx);
    assert!(shows(cx, handle, "一般"));
    // 選択肢の並びは「システム」「日本語」「English」
    click(cx, handle, ("language-choices", 2usize));
    assert_eq!(config(cx, |c| c.language), mawok_core::config::Language::En);
    assert!(shows(cx, handle, "General"));
    assert!(!shows(cx, handle, "一般"));
    assert_eq!(saved(&dir).language, mawok_core::config::Language::En);
}

// --- 既定から変えた印 ---

#[gpui_kit::test]
fn 変更した行にだけ印を出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-modified");
    setup(cx, &dir);
    let handle = open(cx);
    assert!(modified_rows(cx, handle).is_empty());
    configure(cx, |c| {
        c.text_window_always_on_top = !c.text_window_always_on_top
    });
    assert_eq!(
        modified_rows(cx, handle),
        vec!["draft-always-on-top".to_owned()]
    );
    // 読み上げは「変更済み」
    let lang = lang(cx);
    let mark = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.find_all("modified")[0].label().map(str::to_owned)
    });
    assert_eq!(mark.as_deref(), Some(Msg::SettingsModified.text(lang)));
}

// --- 一般 ---

#[gpui_kit::test]
fn 最前面に保てない環境では_常に最前面に表示の行を出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-never-on-top");
    let calls = setup(cx, &dir);
    calls.borrow_mut().never_on_top = true;
    let handle = open(cx);
    assert!(!exists(cx, handle, "draft-always-on-top-switch"));
    assert!(exists(cx, handle, "hide-draft-on-blur-switch"));
}

#[gpui_kit::test]
fn スイッチを切り替えると_その値を保存する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-switches");
    setup(cx, &dir);
    let handle = open(cx);
    type Get = fn(&Config) -> bool;
    let switches: [(&str, Get); 3] = [
        ("draft-always-on-top", |c| c.text_window_always_on_top),
        ("show-draft-buttons", |c| c.show_text_window_buttons),
        ("hide-draft-on-blur", |c| c.hide_text_window_on_blur),
    ];
    for (id, get) in switches {
        let before = config(cx, get);
        let switch = format!("{id}-switch");
        assert_eq!(
            snapshot(cx, handle, switch.clone()).checked(),
            Some(before),
            "{id}"
        );
        click(cx, handle, switch.clone());
        assert_eq!(config(cx, get), !before, "{id}");
        assert_eq!(get(&saved(&dir)), !before, "{id}");
        assert_eq!(
            snapshot(cx, handle, switch).checked(),
            Some(!before),
            "{id}"
        );
    }
    click(cx, handle, "copy");
    let switches: [(&str, Get); 2] = [
        ("trim-trailing", |c| c.trim_trailing_whitespace),
        ("exclude-history", |c| c.exclude_from_clipboard_history),
    ];
    for (id, get) in switches {
        let before = config(cx, get);
        click(cx, handle, format!("{id}-switch"));
        assert_eq!(get(&saved(&dir)), !before, "{id}");
    }
}

#[gpui_kit::test]
fn ログイン時に起動を切り替えると_osに頼んで保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-autostart");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    let before = config(cx, |c| c.autostart);
    calls.borrow_mut().autostart = before;
    click(cx, handle, "autostart-switch");
    assert_eq!(saved(&dir).autostart, !before);
    assert!(
        calls
            .borrow()
            .effects
            .contains(&format!("autostart:{}", !before))
    );
}

#[gpui_kit::test]
fn 行の問題と保存の失敗の知らせは_読み上げに文を渡す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-problem-spoken");
    setup(cx, &dir);
    let handle = open(cx);
    let lang = lang(cx);
    let failed = Msg::SettingsFailed.text(lang);
    cx.update(|cx| {
        cx.global_mut::<Settings>().problems.autostart =
            Some(crate::autostart::AutostartError::TurnedOffInWindows);
    });
    view(cx).update(cx, |view, cx| view.show_error(failed.into(), cx));
    let spoken = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        ["autostart-problem", "settings-error"].map(|id| {
            let found = window.find_all(id);
            found[0].value().map(str::to_owned)
        })
    });
    assert_eq!(
        spoken,
        [
            Some(
                Msg::SettingsAutostartFailedReason
                    .fmt(lang, &[("reason", &lang.autostart_turned_off_in_windows())])
            ),
            Some(failed.to_owned())
        ]
    );
}

#[gpui_kit::test]
#[cfg(not(target_os = "linux"))]
fn 表示するディスプレイを選ぶと_その値を保存する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-display");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, ("draft-display-choices", 1usize));
    assert_eq!(
        saved(&dir).text_window_display,
        mawok_core::config::TextWindowDisplay::Pointer
    );
    // 選んでいるものをもう一度押しても、選ばない状態にはしない
    click(cx, handle, ("draft-display-choices", 1usize));
    assert_eq!(
        saved(&dir).text_window_display,
        mawok_core::config::TextWindowDisplay::Pointer
    );
}

#[gpui_kit::test]
#[cfg(target_os = "linux")]
fn linux_では表示するディスプレイを選べない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-display-linux");
    setup(cx, &dir);
    let handle = open(cx);
    assert!(!exists(cx, handle, "draft-display"));
}

#[gpui_kit::test]
fn osの側で切り替えたログイン時の起動に_設定ウィンドウを合わせる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-autostart-outside");
    let calls = setup(cx, &dir);
    let before = config(cx, |c| c.autostart);
    calls.borrow_mut().autostart = !before;
    // 開いたとき
    let handle = open(cx);
    assert_eq!(config(cx, |c| c.autostart), !before);
    assert_eq!(saved(&dir).autostart, !before);
    assert_eq!(
        snapshot(cx, handle, "autostart-switch").checked(),
        Some(!before)
    );
    // 登録できなかったと知らせている間は、OS の側で登録されるまで知らせを残す
    cx.update(|cx| {
        let settings = cx.global_mut::<Settings>();
        settings.config.autostart = true;
        settings.problems.autostart = Some(crate::autostart::AutostartError::TurnedOffInWindows);
    });
    let mut back = |registered| {
        calls.borrow_mut().autostart = registered;
        gpui_kit::VisualTestContext::from_window(handle, cx).deactivate_window();
        activate(cx, handle);
        let problem = cx.update(|cx| cx.global::<Settings>().problems.autostart.is_some());
        (problem, config(cx, |c| c.autostart))
    };
    assert_eq!(back(false), (true, true));
    assert_eq!(back(true), (false, true));
    assert_eq!(back(false), (false, false));
}

// --- 履歴の件数 ---

fn history_size(view: &SettingsView, cx: &App) -> gpui_kit::FocusHandle {
    view.history_size.read(cx).focus_handle(cx)
}

fn history_size_value(cx: &mut TestAppContext) -> String {
    value(cx, |view, cx| {
        view.history_size.read(cx).value().to_string()
    })
}

#[gpui_kit::test]
fn 設定を開いたまま終了しても打ちかけの件数を保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-tray-quit");
    setup(cx, &dir);
    let handle = open(cx);
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "42");
    cx.update(crate::windows::quit);
    cx.run_until_parked();
    assert_eq!(saved(&dir).text_history_size, 42);
    // 位置と大きさを自分で保存するのは Windows だけ
    #[cfg(windows)]
    assert!(cx.update(|cx| crate::windows::state_file("settings-window-state.json", cx).exists()));
}

#[gpui_kit::test]
fn 履歴の件数は打っている途中では保存せず_欄から離れたときに保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-history-size");
    setup(cx, &dir);
    let handle = open(cx);
    let before = config(cx, |c| c.text_history_size);
    assert_eq!(history_size_value(cx), before.to_string());
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "42");
    assert_eq!(saved(&dir).text_history_size, before);
    blur(cx, handle);
    assert_eq!(saved(&dir).text_history_size, 42);
    // 上限を超えたら、上限に収めて保存し、欄も上限にする
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "99999");
    press(cx, handle, "enter");
    let max = mawok_core::config::MAX_DRAFT_HISTORY_SIZE;
    assert_eq!(saved(&dir).text_history_size, max);
    assert_eq!(history_size_value(cx), max.to_string());
    // 空のまま離れたら保存せず、今の件数に戻す
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    blur(cx, handle);
    assert_eq!(saved(&dir).text_history_size, max);
    assert_eq!(history_size_value(cx), max.to_string());
}

#[gpui_kit::test]
fn 全角の数字で打った件数を保存する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-history-size-wide");
    setup(cx, &dir);
    let handle = open(cx);
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "４２");
    blur(cx, handle);
    assert_eq!(saved(&dir).text_history_size, 42);
    assert_eq!(history_size_value(cx), "42");
}

#[gpui_kit::test]
fn 書き換えていない件数の欄は_ほかで変わった値を元に戻さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-history-size-follow");
    setup(cx, &dir);
    let handle = open(cx);
    let view = view(cx);
    on(cx, handle, |window, cx| {
        let focus = history_size(view.read(cx), cx);
        window.focus(&focus, cx);
    });
    // 欄にフォーカスがあるまま、ほかのデバイスの変更が届いた
    configure(cx, |c| c.text_history_size = 33);
    assert_eq!(history_size_value(cx), "33");
    blur(cx, handle);
    assert_eq!(config(cx, |c| c.text_history_size), 33);
    assert_eq!(saved(&dir).text_history_size, 33);
    // 打っている途中の値は書き換えず、離れたときに保存する
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "4");
    configure(cx, |c| c.text_history_size = 34);
    assert_eq!(history_size_value(cx), "4");
    blur(cx, handle);
    assert_eq!(saved(&dir).text_history_size, 4);
}

#[gpui_kit::test]
fn 打った件数を_欄から離れずに窓を閉じても保存する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-history-size-close");
    setup(cx, &dir);
    let handle = open(cx);
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "7");
    press(cx, handle, "escape");
    assert!(!settings_shown(cx));
    assert_eq!(saved(&dir).text_history_size, 7);
}

#[gpui_kit::test]
fn ピン留めの件数より小さければ欄に理由を出して値を戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-history-pinned");
    setup(cx, &dir);
    // 履歴のファイルに、3件をピン留めしておく
    cx.update(|cx| {
        use mawok_core::history_store::{self, History, HistoryOp};
        let path = crate::history_file::path(cx);
        let mut history = History::default();
        for (at, text) in ["one", "two", "three"].into_iter().enumerate() {
            let text = text.to_owned();
            history = history
                .apply(&HistoryOp::Record { text: text.clone() }, at as u64 * 2 + 1)
                .apply(&HistoryOp::Pin { text }, at as u64 * 2 + 2);
        }
        history_store::save(&path, &history).unwrap();
    });
    let handle = open(cx);
    let before = config(cx, |c| c.text_history_size);
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "2");
    blur(cx, handle);
    let lang = lang(cx);
    assert!(shows(
        cx,
        handle,
        &Msg::SettingsHistorySizePinnedError.fmt(lang, &[("count", &"3".to_owned())])
    ));
    assert_eq!(saved(&dir).text_history_size, before);
    assert_eq!(history_size_value(cx), before.to_string());
    // 欄から離れずに窓を閉じたら、次に開いたときに理由を出す
    clear(cx, handle, |v| Field::Line(v.history_size.clone()));
    type_into(cx, handle, history_size, "1");
    press(cx, handle, "escape");
    assert!(!settings_shown(cx));
    let handle = open(cx);
    assert!(shows(
        cx,
        handle,
        &Msg::SettingsHistorySizePinnedError.fmt(lang, &[("count", &"3".to_owned())])
    ));
    assert_eq!(saved(&dir).text_history_size, before);
}

#[gpui_kit::test]
fn 保存先が戻ったら_保存できなかった知らせを消す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-error-cleared");
    setup(cx, &dir);
    configure(cx, |c| c.text_font_size = 21);
    let handle = open(cx);
    let lang = lang(cx);
    let file = directory(cx).join("settings.toml");
    let written = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, "text_font_size = \n").unwrap();
    super::send(cx, crate::Command::SettingsChanged);
    click(cx, handle, "draft-always-on-top-switch");
    let message = mawok_core::ui::errors::settings_failure(
        mawok_core::error_codes::SETTINGS_FILE_UNREADABLE,
        lang,
    );
    assert!(shows(cx, handle, &message));
    std::fs::write(&file, written).unwrap();
    super::send(cx, crate::Command::SettingsChanged);
    assert!(!shows(cx, handle, &message));
}

#[gpui_kit::test]
fn 確認を開いたまま表示言語が変わると_確認も新しい言語で出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-confirm-language");
    setup(cx, &dir);
    configure(cx, |c| c.language = Language::Ja);
    let handle = open(cx);
    click(cx, handle, "clear-history");
    let title = Msg::SettingsDraftHistoryClearTitle;
    assert!(asks(cx, handle, title.text(Lang::Ja)));
    // ほかのデバイスで変えた設定が届いたとき
    configure(cx, |c| c.language = Language::En);
    assert!(asks(cx, handle, title.text(Lang::En)));
    assert!(!asks(cx, handle, title.text(Lang::Ja)));
}

#[gpui_kit::test]
fn 履歴を削除で確かめてから履歴を消し_キャンセルでは消さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-clear-history");
    setup(cx, &dir);
    cx.update(|cx| {
        cx.global_mut::<DraftState>().history.record("keep me");
        crate::history_file::save(cx);
    });
    cx.run_until_parked();
    let handle = open(cx);
    click(cx, handle, "clear-history");
    let lang = lang(cx);
    assert!(asks(
        cx,
        handle,
        Msg::SettingsDraftHistoryClearTitle.text(lang)
    ));
    click(cx, handle, "cancel");
    assert_eq!(
        cx.update(|cx| cx.global::<DraftState>().history.entries()),
        vec!["keep me"]
    );
    click(cx, handle, "clear-history");
    click(cx, handle, "ok");
    assert!(
        cx.update(|cx| cx.global::<DraftState>().history.entries())
            .is_empty()
    );
    let file = dir.join("local/history.json");
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap_or_default()
            .contains("keep me")
    );
}

// --- テキストの見た目 ---

fn font_family(view: &SettingsView, cx: &App) -> gpui_kit::FocusHandle {
    view.font_family.read(cx).focus_handle(cx)
}

fn font_size(view: &SettingsView, cx: &App) -> gpui_kit::FocusHandle {
    view.font_size.read(cx).focus_handle(cx)
}

#[gpui_kit::test]
fn 背景の不透明度は_つまみを動かす間テキストウィンドウに出し_動かし終えたら保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-opacity");
    setup(cx, &dir);
    toggle(cx);
    let handle = open(cx);
    assert!(exists(cx, handle, "draft-opacity"));
    let view = view(cx);
    let slider = cx.update(|cx| view.read(cx).opacity.clone());
    let opacity = |cx: &mut TestAppContext| cx.update(|cx| slider.read(cx).value().end());
    // 描き直しを頼まずに見るので、テキストウィンドウに反映されていなければ前の濃さのまま
    let draft_window = text_window(cx).unwrap();
    let alpha = |cx: &mut TestAppContext| (painted_alpha(cx, draft_window) * 100.).round();
    let drag = |cx: &mut TestAppContext, value: f32| {
        on(cx, handle, |window, cx| {
            slider.update(cx, |slider, cx| {
                slider.set_value(value, window, cx);
                cx.emit(SliderEvent::Change(value.into()));
            })
        });
        cx.run_until_parked();
    };
    assert_eq!(opacity(cx), 100.);
    assert_eq!(alpha(cx), 100.);
    // 動かしている間は、見せるだけで保存しない
    drag(cx, 60.);
    assert_eq!(alpha(cx), 60.);
    assert_eq!(saved(&dir).text_window_opacity, 100);
    // その間にほかの項目が変わっても、つまみも見せている濃さも戻さない
    configure(cx, |c| c.text_font_size = 20);
    assert_eq!(opacity(cx), 60.);
    assert_eq!(alpha(cx), 60.);
    on(cx, handle, |_, cx| {
        slider.update(cx, |_, cx| cx.emit(SliderEvent::Release(60f32.into())))
    });
    cx.run_until_parked();
    assert_eq!(saved(&dir).text_window_opacity, 60);
    assert_eq!(alpha(cx), 60.);
    // キーと読み上げの操作は、1回ごとに確定する
    on(cx, handle, |window, cx| {
        slider.update(cx, |slider, cx| slider.step_thumb(false, -5., window, cx))
    });
    cx.run_until_parked();
    assert_eq!(saved(&dir).text_window_opacity, 55);
    // ほかのデバイスで変えた値に、つまみを合わせる
    configure(cx, |c| c.text_window_opacity = 30);
    assert_eq!(opacity(cx), 30.);
    assert_eq!(alpha(cx), 30.);
    // 動かしている途中に設定を閉じたら、保存した濃さに戻す
    drag(cx, 80.);
    assert_eq!(alpha(cx), 80.);
    press(cx, handle, "escape");
    assert_eq!(alpha(cx), 30.);
    // 閉じた後に届いたつまみの動きは反映しない
    cx.update(|cx| crate::draft::preview_opacity(Some(80), cx));
    assert_eq!(alpha(cx), 30.);
}

#[gpui_kit::test]
fn フォント名と大きさを保存し_大きさは確定したときに範囲へ収める(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-font");
    setup(cx, &dir);
    configure(cx, |c| {
        c.text_font_family = "Osaka".into();
        c.text_font_size = 18;
    });
    let handle = open(cx);
    click(cx, handle, "draft");
    assert_eq!(
        value(cx, |v, cx| v.font_family.read(cx).value().to_string()),
        "Osaka"
    );
    assert_eq!(
        value(cx, |v, cx| v.font_size.read(cx).value().to_string()),
        "18"
    );
    clear(cx, handle, |v| Field::Line(v.font_family.clone()));
    type_into(cx, handle, font_family, "Menlo");
    assert_eq!(saved(&dir).text_font_family, "Menlo");
    assert_eq!(saved(&dir).text_font_size, 18);
    // 1文字ずつ打つ途中の値では、欄を書き換えない
    clear(cx, handle, |v| Field::Line(v.font_size.clone()));
    type_into(cx, handle, font_size, "2");
    assert_eq!(
        value(cx, |v, cx| v.font_size.read(cx).value().to_string()),
        "2"
    );
    type_into(cx, handle, font_size, "00");
    press(cx, handle, "enter");
    let max = mawok_core::config::MAX_DRAFT_FONT_SIZE;
    assert_eq!(saved(&dir).text_font_size, max);
    assert_eq!(
        value(cx, |v, cx| v.font_size.read(cx).value().to_string()),
        max.to_string()
    );
    // ほかの窓（テキストウィンドウのキー）で変えた大きさを出す
    blur(cx, handle);
    configure(cx, |c| c.text_font_size = 20);
    assert_eq!(
        value(cx, |v, cx| v.font_size.read(cx).value().to_string()),
        "20"
    );
}

#[gpui_kit::test]
fn 文字色は_rgb_を_rrggbb_に揃えて保存し_読めない値は保存せずその旨を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-color");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "draft");
    // 既定のままなら、欄に標準の色を出す
    assert_eq!(
        value(cx, |v, cx| v.colors[0].input.read(cx).value().to_string()),
        mawok_core::ui::color::DEFAULT_TEXT_COLOR_LIGHT
    );
    let input = |v: &SettingsView, cx: &App| v.colors[0].input.read(cx).focus_handle(cx);
    clear(cx, handle, |v| Field::Line(v.colors[0].input.clone()));
    type_into(cx, handle, input, "#abc");
    assert_eq!(saved(&dir).text_color_light, "#aabbcc");
    // 全体を選んで打ち替える
    let view = view(cx);
    on(cx, handle, |window, cx| {
        let focus = input(view.read(cx), cx);
        window.focus(&focus, cx);
        window.press(&primary("a"), cx);
        window.input("blue-ish", cx);
    });
    assert_eq!(saved(&dir).text_color_light, "#aabbcc");
    let lang = lang(cx);
    assert!(shows(
        cx,
        handle,
        &Msg::SettingsDraftTextColorInvalid.fmt(lang, &[("value", &"blue-ish".to_owned())])
    ));
}

#[gpui_kit::test]
fn 入力欄の案内は書き換えると保存し_空なら出さない設定_既定に戻すと既定にする(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-guidance");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "draft");
    // 既定のままなら、既定に戻すは押せない
    assert_eq!(
        snapshot(cx, handle, "guidance-reset").disabled(),
        Some(true)
    );
    let guidance = |v: &SettingsView, cx: &App| v.guidance.read(cx).focus_handle(cx);
    clear(cx, handle, |v| Field::Area(v.guidance.clone()));
    assert_eq!(saved(&dir).input_guidance.as_deref(), Some(""));
    type_into(cx, handle, guidance, "メモ");
    assert_eq!(saved(&dir).input_guidance.as_deref(), Some("メモ"));
    assert_ne!(
        snapshot(cx, handle, "guidance-reset").disabled(),
        Some(true)
    );
    click(cx, handle, "guidance-reset");
    assert_eq!(saved(&dir).input_guidance, None);
    assert_ne!(
        value(cx, |v, cx| v.guidance.read(cx).value().to_string()),
        "メモ"
    );
}

// --- コピーの整え ---

#[gpui_kit::test]
fn 句読点と全角半角は選ぶと保存し_カタカナには半角を出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-widths");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "copy");
    assert_eq!(
        snapshot(cx, handle, ("punctuation", 0usize)).checked(),
        Some(true)
    );
    click(cx, handle, ("punctuation", 1usize));
    assert_eq!(saved(&dir).punctuation_style, PunctuationStyle::Kutouten);
    // 選んでいるものをもう一度押しても、揃えないには戻さない
    click(cx, handle, ("punctuation", 1usize));
    assert_eq!(saved(&dir).punctuation_style, PunctuationStyle::Kutouten);
    click(cx, handle, ("digit", 2usize));
    let widths = saved(&dir).char_widths;
    assert_eq!(widths.digit, WidthStyle::Half);
    assert_eq!(widths.alphabet, WidthStyle::Keep);
    assert!(exists(cx, handle, ("katakana", 1usize)));
    assert!(!exists(cx, handle, ("katakana", 2usize)));
}

fn replacement_key(cx: &mut TestAppContext, index: usize) -> usize {
    value(cx, move |v, _| v.replacements.rows[index].key.to_string())
        .parse()
        .unwrap()
}

fn replacement_rows(cx: &mut TestAppContext) -> Vec<(String, String)> {
    let view = view(cx);
    cx.update(|cx| {
        let view = view.read(cx);
        view.replacements
            .rows
            .iter()
            .map(|row| {
                let inputs = &view.replacement_inputs[&row.key];
                (
                    inputs.from.read(cx).value().to_string(),
                    inputs.to.read(cx).value().to_string(),
                )
            })
            .collect()
    })
}

#[gpui_kit::test]
fn 置き換え辞書は保存されている行を出し_追加_入力_無効_削除をそのつど保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-replacements");
    setup(cx, &dir);
    configure(cx, |c| {
        c.replacements = vec![replacement("よろ", "よろしくお願いします")]
    });
    let handle = open(cx);
    click(cx, handle, "copy");
    assert_eq!(
        replacement_rows(cx),
        vec![("よろ".to_owned(), "よろしくお願いします".to_owned())]
    );
    // 置き換え元を行の操作名に含める
    let key = replacement_key(cx, 0);
    let lang = lang(cx);
    let switch = snapshot(cx, handle, ("replacement-enabled", key));
    assert_eq!(
        switch.label(),
        Some(
            Msg::SettingsReplacementsEnabled
                .fmt(lang, &[("from", &"よろ".to_owned())])
                .as_str()
        )
    );
    // 追加すると空の行のまま保存し、置き換える前の欄へフォーカスを移す
    click(cx, handle, "replacements-add");
    assert_eq!(saved(&dir).replacements.len(), 2);
    let focused = cx.update(|cx| {
        let view = windows::settings_view(cx).unwrap();
        let view = view.read(cx);
        let row = &view.replacements.rows[1];
        view.replacement_inputs[&row.key]
            .from
            .read(cx)
            .focus_handle(cx)
    });
    assert!(on(cx, handle, |window, _| focused.is_focused(window)));
    on(cx, handle, |window, cx| window.input("tks", cx));
    assert_eq!(saved(&dir).replacements[1].from, "tks");
    // 空白だけの置き換え元は共通の名前を使う
    let second = replacement_key(cx, 1);
    clear(cx, handle, |v| {
        let row = &v.replacements.rows[1];
        Field::Line(v.replacement_inputs[&row.key].from.clone())
    });
    type_into(
        cx,
        handle,
        |v, cx| {
            let row = &v.replacements.rows[1];
            v.replacement_inputs[&row.key]
                .from
                .read(cx)
                .focus_handle(cx)
        },
        " ",
    );
    assert_eq!(
        snapshot(cx, handle, ("replacement-enabled", second)).label(),
        Some(Msg::SettingsReplacementsEnabledUnnamed.text(lang))
    );
    // スイッチを切ると、その行だけを無効にする
    click(cx, handle, ("replacement-enabled", key));
    let stored = saved(&dir).replacements;
    assert!(!stored[0].enabled);
    assert!(stored[1].enabled);
    // 削除すると、その行を除いて保存する
    click(cx, handle, ("replacement-remove", key));
    let stored = saved(&dir).replacements;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].from, " ");
}

#[gpui_kit::test]
fn 置き換え辞書は6件から絞り込みを出し_当たる行がなければその旨を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-replacements-filter");
    setup(cx, &dir);
    configure(cx, |c| {
        c.replacements = (0..5).map(|i| replacement(&format!("k{i}"), "v")).collect()
    });
    let handle = open(cx);
    click(cx, handle, "copy");
    let filter = |v: &SettingsView, cx: &App| v.replacement_filter.read(cx).focus_handle(cx);
    assert!(!exists(cx, handle, "replacements-filter"));
    // ほかのデバイスで足した行が届く
    configure(cx, |c| c.replacements.push(replacement("k5", "v")));
    cx.update(windows::config_replaced);
    cx.run_until_parked();
    assert!(exists(cx, handle, "replacements-filter"));
    type_into(cx, handle, filter, "k3");
    assert_eq!(replacement_rows(cx).len(), 6);
    let keys: Vec<usize> = (0..6).map(|index| replacement_key(cx, index)).collect();
    let shown_id = keys[3];
    for (index, key) in keys.into_iter().enumerate() {
        assert_eq!(
            exists(cx, handle, ("replacement", key)),
            index == 3,
            "{index}"
        );
    }
    // 絞り込んだ行を書き換えて当たらなくなっても、語を変えるまで出したままにする
    let shown = view(cx);
    let shown = cx.update(|cx| shown.read(cx).replacements.rows[3].key);
    clear(cx, handle, move |v| {
        Field::Line(v.replacement_inputs[&shown].from.clone())
    });
    type_into(
        cx,
        handle,
        move |v, cx| v.replacement_inputs[&shown].from.read(cx).focus_handle(cx),
        "qq",
    );
    assert_eq!(saved(&dir).replacements[3].from, "qq");
    assert!(exists(cx, handle, ("replacement", shown_id)));
    type_into(cx, handle, filter, "zz");
    let lang = lang(cx);
    assert!(shows(cx, handle, Msg::SettingsFilterNoMatch.text(lang)));
}

#[gpui_kit::test]
fn 辞書が空のときは行を出さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-replacements-empty");
    setup(cx, &dir);
    configure(cx, |c| c.replacements.clear());
    let handle = open(cx);
    click(cx, handle, "copy");
    assert!(!exists(cx, handle, "replacements"));
    assert!(exists(cx, handle, "replacements-add"));
}

/// アイコンだけのボタンは、読み上げ名と同じ文言をポインターを合わせたときにも出す（ツールチップは読み上げでは説明として届く）
#[gpui_kit::test]
fn 行のアイコンだけのボタンは_名前をツールチップにも出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-icon-tooltips");
    setup(cx, &dir);
    configure(cx, |c| {
        c.replacements = vec![replacement("よろ", "よろしくお願いします")];
        c.snippets = vec![snippet("a", "1")];
    });
    let handle = open(cx);
    let lang = lang(cx);
    click(cx, handle, "copy");
    let key = replacement_key(cx, 0);
    let remove = snapshot(cx, handle, ("replacement-remove", key));
    let name = Msg::SettingsReplacementsRemove.fmt(lang, &[("from", &"よろ")]);
    assert_eq!(remove.label(), Some(name.as_str()));
    assert_eq!(remove.description(), Some(name.as_str()));
    click(cx, handle, "snippets");
    let key = snippet_key(cx, 0);
    let menu = snapshot(cx, handle, ("snippet-menu", key));
    let name = Msg::SettingsRowMenu.fmt(lang, &[("name", &"a")]);
    assert_eq!(menu.label(), Some(name.as_str()));
    assert_eq!(menu.description(), Some(name.as_str()));
}

// --- 定型文 ---

fn snippet_key(cx: &mut TestAppContext, index: usize) -> usize {
    value(cx, move |v, _| v.snippets.rows[index].key.to_string())
        .parse()
        .unwrap()
}

/// 行の「…」メニューを開き、名前の項目を押す
fn menu(cx: &mut TestAppContext, handle: AnyWindowHandle, key: usize, item: &str) {
    click(cx, handle, ("snippet-menu", key));
    choose_menu_item(cx, handle, item);
}

fn menu_item_disabled(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    key: usize,
    item: &str,
) -> Option<bool> {
    click(cx, handle, ("snippet-menu", key));
    let disabled = on(cx, handle, |window, cx| {
        let ix = menu_item(window, cx, item)?;
        Some(window.within("popup-menu").find(ix).disabled() == Some(true))
    });
    press(cx, handle, "escape");
    disabled
}

fn saved_names(dir: &TempDir) -> Vec<String> {
    saved(dir).snippets.into_iter().map(|s| s.name).collect()
}

#[gpui_kit::test]
fn 定型文は名前と本文の頭を出し_押すと開いて名前と本文の欄を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![
            snippet("挨拶", "こんにちは\n二行目"),
            snippet("  ", "本文だけ"),
        ]
    });
    let handle = open(cx);
    click(cx, handle, "snippets");
    let lang = lang(cx);
    let shown = texts(cx, handle);
    assert!(shown.contains(&"挨拶".to_owned()));
    assert!(shown.contains(&"こんにちは".to_owned()));
    assert!(!shown.contains(&"二行目".to_owned()));
    assert!(!shown.contains(&Msg::SettingsRowEmpty.text(lang).to_owned()));
    // 名前も本文も空の行は「未入力」と出す
    click(cx, handle, "snippets-add");
    assert!(shows(cx, handle, Msg::SettingsRowEmpty.text(lang)));
    // 空白だけの名前は、本文を操作名に使う
    let third = snippet_key(cx, 1);
    assert_eq!(
        snapshot(cx, handle, ("snippet-enabled", third)).label(),
        Some(
            Msg::SettingsSnippetsEnabled
                .fmt(lang, &[("name", &"本文だけ".to_owned())])
                .as_str()
        )
    );
    let first = snippet_key(cx, 0);
    assert!(!exists(cx, handle, ("snippet-fields", first)));
    click(cx, handle, ("snippet-toggle", first));
    assert!(exists(cx, handle, ("snippet-fields", first)));
    assert_eq!(
        value(cx, |v, cx| {
            let row = &v.snippets.rows[0];
            v.snippet_inputs[&row.key].body.read(cx).value().to_string()
        }),
        "こんにちは\n二行目"
    );
}

#[gpui_kit::test]
fn 定型文を追加すると空の1件のまま保存し_名前の欄にフォーカスを移し_打つとそのつど保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-add");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "1")]);
    let handle = open(cx);
    click(cx, handle, "snippets");
    click(cx, handle, "snippets-add");
    assert_eq!(saved(&dir).snippets.len(), 2);
    let key = snippet_key(cx, 1);
    assert!(exists(cx, handle, ("snippet-fields", key)));
    let lang = lang(cx);
    assert!(shows(cx, handle, Msg::SettingsSnippetsName.text(lang)));
    on(cx, handle, |window, cx| window.input("署名", cx));
    assert_eq!(saved(&dir).snippets[1].name, "署名");
    type_into(
        cx,
        handle,
        |v, cx| {
            let row = &v.snippets.rows[1];
            v.snippet_inputs[&row.key].body.read(cx).focus_handle(cx)
        },
        "山田",
    );
    assert_eq!(saved(&dir).snippets[1].body, "山田");
    // 空の行が残っていれば、追加しても足さずにその行へ戻り、分類を離れると捨てる
    click(cx, handle, "snippets-add");
    click(cx, handle, "snippets-add");
    assert_eq!(value(cx, |v, _| v.snippets.rows.len().to_string()), "3");
    click(cx, handle, "general");
    click(cx, handle, "snippets");
    assert_eq!(saved(&dir).snippets.len(), 2);
    assert_eq!(value(cx, |v, _| v.snippets.rows.len().to_string()), "2");
}

#[gpui_kit::test]
fn スイッチを切ると_消さずに使わない定型文として保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-enabled");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("a", "1"), snippet("b", "2")]
    });
    let handle = open(cx);
    click(cx, handle, "snippets");
    let key = snippet_key(cx, 0);
    click(cx, handle, ("snippet-enabled", key));
    let stored = saved(&dir).snippets;
    assert_eq!(stored.len(), 2);
    assert!(!stored[0].enabled);
    assert!(stored[1].enabled);
}

#[gpui_kit::test]
fn メニューの移動で並べ替えて保存し_端の行では押せなくする(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-move");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("a", "1"), snippet("b", "2"), snippet("c", "3")]
    });
    let handle = open(cx);
    click(cx, handle, "snippets");
    let lang = lang(cx);
    let first = snippet_key(cx, 0);
    assert_eq!(
        menu_item_disabled(cx, handle, first, Msg::SettingsReorderUp.text(lang)),
        Some(true)
    );
    assert_eq!(
        menu_item_disabled(cx, handle, first, Msg::SettingsReorderTop.text(lang)),
        Some(true)
    );
    assert_eq!(
        menu_item_disabled(cx, handle, first, Msg::SettingsReorderDown.text(lang)),
        Some(false)
    );
    menu(cx, handle, first, Msg::SettingsReorderDown.text(lang));
    assert_eq!(saved_names(&dir), ["b", "a", "c"]);
    let a = snippet_key(cx, 1);
    menu(cx, handle, a, Msg::SettingsReorderUp.text(lang));
    assert_eq!(saved_names(&dir), ["a", "b", "c"]);
    menu(cx, handle, a, Msg::SettingsReorderBottom.text(lang));
    assert_eq!(saved_names(&dir), ["b", "c", "a"]);
    let last = snippet_key(cx, 2);
    assert_eq!(
        menu_item_disabled(cx, handle, last, Msg::SettingsReorderDown.text(lang)),
        Some(true)
    );
    assert_eq!(
        menu_item_disabled(cx, handle, last, Msg::SettingsReorderBottom.text(lang)),
        Some(true)
    );
    menu(cx, handle, last, Msg::SettingsReorderTop.text(lang));
    assert_eq!(saved_names(&dir), ["a", "b", "c"]);
}

#[gpui_kit::test]
fn 削除すると_その1件を除いて保存し_同じ位置の行の_メニューにフォーカスを移す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-remove");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = vec![snippet("a", "1"), snippet("b", "2"), snippet("c", "3")]
    });
    let handle = open(cx);
    click(cx, handle, "snippets");
    let lang = lang(cx);
    let second = snippet_key(cx, 1);
    let third = snippet_key(cx, 2);
    menu(cx, handle, second, Msg::SettingsRowRemove.text(lang));
    assert_eq!(saved_names(&dir), ["a", "c"]);
    assert_eq!(
        snapshot(cx, handle, ("snippet-menu", third)).focused(),
        Some(true)
    );
    // 末尾を消したら、前の行の「…」へ
    let first = snippet_key(cx, 0);
    menu(cx, handle, third, Msg::SettingsRowRemove.text(lang));
    assert_eq!(saved_names(&dir), ["a"]);
    assert_eq!(
        snapshot(cx, handle, ("snippet-menu", first)).focused(),
        Some(true)
    );
    // 1件だけなら、メニューに移動を出さず削除だけにする
    assert_eq!(
        menu_item_disabled(cx, handle, first, Msg::SettingsReorderDown.text(lang)),
        None
    );
    assert_eq!(
        menu_item_disabled(cx, handle, first, Msg::SettingsRowRemove.text(lang)),
        Some(false)
    );
}

#[gpui_kit::test]
fn メニューの中の_esc_はメニューだけを閉じ_次の_esc_で設定の窓を閉じる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-menu-escape");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "1")]);
    let handle = open(cx);
    click(cx, handle, "snippets");
    let key = snippet_key(cx, 0);
    click(cx, handle, ("snippet-menu", key));
    assert!(exists(cx, handle, "popup-menu"));
    press(cx, handle, "escape");
    assert!(settings_shown(cx));
    assert!(!exists(cx, handle, "popup-menu"));
    press(cx, handle, "escape");
    assert!(!settings_shown(cx));
}

#[gpui_kit::test]
fn 消去までの時間のメニューの中の_esc_はメニューだけを閉じ_項目を選んだ後の_esc_は設定の窓を閉じる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-clear-after-menu-escape");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "general");
    click(cx, handle, "clear-text-after-select");
    assert!(exists(cx, handle, "popup-menu"));
    press(cx, handle, "escape");
    assert!(settings_shown(cx));
    assert!(!exists(cx, handle, "popup-menu"));
    // 項目を選んで閉じた後も、Esc は設定の窓に効く
    click(cx, handle, "clear-text-after-select");
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(1usize, cx);
    });
    assert!(!exists(cx, handle, "popup-menu"));
    assert_eq!(
        saved(&dir).clear_text_after,
        mawok_core::config::ClearTextAfter::Seconds30
    );
    press(cx, handle, "escape");
    assert!(!settings_shown(cx));
}

#[gpui_kit::test]
fn 既定の入力欄の案内は_開いたままホットキーや表示言語を変えると作り直し_書き換えた案内は変えない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-guidance-follow");
    setup(cx, &dir);
    configure(cx, |c| c.language = mawok_core::config::Language::Ja);
    let handle = open(cx);
    click(cx, handle, "draft");
    let shown =
        |cx: &mut TestAppContext| value(cx, |v, cx| v.guidance.read(cx).value().to_string());
    let japanese = shown(cx);
    configure(cx, |c| c.language = mawok_core::config::Language::En);
    let english = shown(cx);
    assert_ne!(english, japanese);
    configure(cx, |c| c.hotkey = "Ctrl+Alt+KeyK".into());
    assert_ne!(shown(cx), english);
    // 作り直しを、利用者の書き換えとして保存しない
    assert_eq!(saved(&dir).input_guidance, None);
    configure(cx, |c| c.input_guidance = Some("メモ".into()));
    cx.update(windows::config_replaced);
    cx.run_until_parked();
    assert_eq!(shown(cx), "メモ");
    configure(cx, |c| c.language = mawok_core::config::Language::Ja);
    assert_eq!(shown(cx), "メモ");
}

#[gpui_kit::test]
fn テキストウィンドウから足した定型文とファイルの変更を_開いている並びに出し_その後の保存に含める(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-external");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "1")]);
    let handle = open(cx);
    click(cx, handle, "snippets");
    cx.update(|cx| {
        settings::update(cx, |c| c.snippets.push(snippet("from-text-window", "x"))).unwrap();
        windows::snippet_added(snippet("from-text-window", "x"), cx);
    });
    cx.run_until_parked();
    assert!(shows(cx, handle, "from-text-window"));
    let key = snippet_key(cx, 0);
    click(cx, handle, ("snippet-enabled", key));
    assert_eq!(saved_names(&dir), ["a", "from-text-window"]);
}

#[gpui_kit::test]
fn 定型文は6件から絞り込みを出し_絞り込んでいる間は並べ替えを出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-snippets-filter");
    setup(cx, &dir);
    configure(cx, |c| {
        c.snippets = (0..6)
            .map(|i| snippet(&format!("name{i}"), &format!("body{i}")))
            .collect()
    });
    let handle = open(cx);
    click(cx, handle, "snippets");
    let first = snippet_key(cx, 0);
    assert!(exists(cx, handle, ("snippet-grip", first)));
    type_into(
        cx,
        handle,
        |v, cx| v.snippet_filter.read(cx).focus_handle(cx),
        "body3",
    );
    let shown = texts(cx, handle);
    assert!(shown.contains(&"name3".to_owned()));
    assert!(!shown.contains(&"name0".to_owned()));
    let third = snippet_key(cx, 3);
    assert!(!exists(cx, handle, ("snippet-grip", third)));
    let lang = lang(cx);
    assert_eq!(
        menu_item_disabled(cx, handle, third, Msg::SettingsReorderUp.text(lang)),
        None
    );
    type_into(
        cx,
        handle,
        |v, cx| v.snippet_filter.read(cx).focus_handle(cx),
        "zz",
    );
    assert!(shows(cx, handle, Msg::SettingsFilterNoMatch.text(lang)));
}

// --- キー操作 ---

#[gpui_kit::test]
fn 操作ごとに今のキーを出し_割り当てのない操作は_なし_と出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-keys");
    setup(cx, &dir);
    configure(cx, |c| {
        *c.text_window_keys.get_mut(DraftAction::New) = String::new();
    });
    let handle = open(cx);
    click(cx, handle, "keys");
    let lang = lang(cx);
    let new = snapshot(cx, handle, "key-new");
    assert!(
        new.label()
            .unwrap()
            .contains(Msg::SettingsKeyNone.text(lang))
    );
    let copy = snapshot(cx, handle, "key-copy");
    assert!(
        !copy
            .label()
            .unwrap()
            .contains(Msg::SettingsKeyNone.text(lang))
    );
    assert!(texts(cx, handle).iter().any(|t| t == "Enter" || t == "↩"));
}

#[gpui_kit::test]
fn デスクトップのキーがないときはコマンドを案内する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-desktop-hotkey-none");
    let calls = setup(cx, &dir);
    calls.borrow_mut().hotkey_by_desktop = true;
    let handle = open(cx);
    click(cx, handle, "keys");
    assert!(exists(cx, handle, "hotkey-command"));
    assert!(!exists(cx, handle, "hotkey-button"));
}

#[gpui_kit::test]
fn デスクトップのキーを表示し変更画面を開く(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-desktop-hotkey-configure");
    let calls = setup(cx, &dir);
    desktop_hotkey(
        &calls,
        "Ctrl+Shift+Space",
        Some("CommandOrControl+Shift+Space"),
        true,
    );
    let handle = open(cx);
    click(cx, handle, "keys");
    let labels = mawok_core::ui::keys::key_labels(
        "CommandOrControl+Shift+Space",
        mawok_core::draft_keys::Platform::current(),
    );
    let shown = texts(cx, handle);
    for label in labels {
        assert!(shown.iter().any(|text| text == &label));
    }
    assert!(!exists(cx, handle, "hotkey-command"));
    assert!(!exists(cx, handle, "hotkey-button"));
    assert!(exists(cx, handle, "hotkey-configure-desktop"));
    click(cx, handle, "hotkey-configure-desktop");
    assert_eq!(calls.borrow().configure_desktop_hotkey, 1);
}

#[gpui_kit::test]
fn デスクトップの変更画面を開けないときは設定で変えると案内する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-desktop-hotkey-fixed");
    let calls = setup(cx, &dir);
    desktop_hotkey(&calls, "未知のキー", None, false);
    let handle = open(cx);
    click(cx, handle, "keys");
    let lang = lang(cx);
    assert!(shows(cx, handle, "未知のキー"));
    assert!(shows(
        cx,
        handle,
        Msg::SettingsHotkeyChangeInDesktop.text(lang)
    ));
    assert!(!exists(cx, handle, "hotkey-configure-desktop"));
    assert!(!exists(cx, handle, "hotkey-command"));
}

#[gpui_kit::test]
fn ホットキーの記録は修飾キーと組み合わせたキーで登録し_esc_では記録をやめるだけで窓を閉じない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-hotkey-record");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "keys");
    let old = config(cx, |c| c.hotkey.clone());
    click(cx, handle, "hotkey-button");
    assert!(exists(cx, handle, "hotkey-recording"));
    // 押したキーでテキストウィンドウが出ないよう、今のホットキーを止める
    assert!(!calls.borrow().registered.contains(&old));
    // 修飾キーなしのキーでは登録せず、次のキーを待つ
    press(cx, handle, "k");
    assert!(exists(cx, handle, "hotkey-recording"));
    press(cx, handle, "escape");
    assert!(settings_shown(cx));
    assert!(!exists(cx, handle, "hotkey-recording"));
    assert!(calls.borrow().registered.contains(&old));
    click(cx, handle, "hotkey-button");
    press(cx, handle, "ctrl-alt-k");
    assert!(!exists(cx, handle, "hotkey-recording"));
    let new = saved(&dir).hotkey;
    assert_ne!(new, old);
    assert!(new.ends_with("KeyK"), "{new}");
    assert!(calls.borrow().registered.contains(&new));
    assert!(!calls.borrow().registered.contains(&old));
}

#[gpui_kit::test]
fn ホットキーを登録できなければ_押したキーと今のホットキーを添えてその旨を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-hotkey-taken");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "keys");
    // Ctrl は、macOS では Control、ほかでは CommandOrControl と書く
    for taken in ["CommandOrControl+Alt+KeyJ", "Control+Alt+KeyJ"] {
        calls.borrow_mut().taken.insert(taken.into());
    }
    let old = config(cx, |c| c.hotkey.clone());
    click(cx, handle, "hotkey-button");
    press(cx, handle, "ctrl-alt-j");
    assert_eq!(saved(&dir).hotkey, old);
    assert!(exists(cx, handle, "hotkey-error"));
    // もう一度記録を始めると、前に出した登録できなかった旨を消す
    click(cx, handle, "hotkey-button");
    assert!(!exists(cx, handle, "hotkey-error"));
}

#[gpui_kit::test]
fn ホットキーの記録中に分類を切り替えたり窓を離れたら_記録をやめてホットキーを戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-hotkey-leave");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "keys");
    let old = config(cx, |c| c.hotkey.clone());
    click(cx, handle, "hotkey-button");
    click(cx, handle, "general");
    click(cx, handle, "keys");
    assert!(!exists(cx, handle, "hotkey-recording"));
    assert!(calls.borrow().registered.contains(&old));
    click(cx, handle, "hotkey-button");
    gpui_kit::VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.run_until_parked();
    assert!(!exists(cx, handle, "hotkey-recording"));
    assert!(calls.borrow().registered.contains(&old));
}

#[gpui_kit::test]
fn 操作のキーを割り当て_重なりを断ったら使っている操作をその行に出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-draft-keys");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "keys");
    let old_hotkey = config(cx, |c| c.hotkey.clone());
    click(cx, handle, "key-new");
    assert!(exists(cx, handle, "action-new-recording"));
    // 記録中だけ「既定に戻す」と「外す」を出す
    assert!(exists(cx, handle, "action-new-reset"));
    assert!(exists(cx, handle, "action-new-clear"));
    press(cx, handle, "ctrl-alt-n");
    assert!(!exists(cx, handle, "action-new-recording"));
    let key = saved(&dir)
        .text_window_keys
        .get(DraftAction::New)
        .to_owned();
    assert!(key.contains("KeyN"), "{key}");
    // 止めていたホットキーを戻す
    assert!(calls.borrow().registered.contains(&old_hotkey));
    // ほかの操作と同じキーは断り、どの操作で使っているかを出す
    let copy_key = config(cx, |c| c.text_window_keys.get(DraftAction::Copy).to_owned());
    click(cx, handle, "key-new");
    press(cx, handle, &primary("enter"));
    assert_eq!(
        saved(&dir).text_window_keys.get(DraftAction::Copy),
        copy_key.as_str()
    );
    assert!(exists(cx, handle, "key-error-new"));
    let copy = mawok_core::ui::keys::draft_action_label(DraftAction::Copy, lang(cx));
    let message = value(cx, |v, _| {
        v.key_error
            .as_ref()
            .map(|(_, message)| message.clone())
            .unwrap_or_default()
    });
    assert!(message.contains(copy), "{message}");
    // 外すと「なし」にする
    click(cx, handle, "key-new");
    click(cx, handle, "action-new-clear");
    assert_eq!(saved(&dir).text_window_keys.get(DraftAction::New), "");
    // 既定に戻す
    click(cx, handle, "key-new");
    click(cx, handle, "action-new-reset");
    assert_eq!(
        saved(&dir).text_window_keys.get(DraftAction::New),
        mawok_core::draft_keys::DraftKeys::default().get(DraftAction::New)
    );
}

#[gpui_kit::test]
fn 操作のキーの記録中の_esc_は記録をやめて窓を閉じない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-draft-key-escape");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "keys");
    let before = config(cx, |c| c.text_window_keys.clone());
    click(cx, handle, "key-new");
    press(cx, handle, "escape");
    assert!(settings_shown(cx));
    assert!(!exists(cx, handle, "action-new-recording"));
    assert_eq!(saved(&dir).text_window_keys, before);
}

#[gpui_kit::test]
fn ホットキーを外していたら_なし_と出し_外すは押せない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-hotkey-none");
    setup(cx, &dir);
    configure(cx, |c| c.hotkey = String::new());
    let handle = open(cx);
    click(cx, handle, "keys");
    let lang = lang(cx);
    assert!(
        snapshot(cx, handle, "hotkey-button")
            .label()
            .unwrap()
            .contains(Msg::SettingsKeyNone.text(lang))
    );
    click(cx, handle, "hotkey-button");
    assert_eq!(snapshot(cx, handle, "hotkey-clear").disabled(), Some(true));
}

// --- このアプリについて ---

#[gpui_kit::test]
fn このアプリについては名前_版_リンクを出し_押すとブラウザーで開く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-about");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "about");
    let lang = lang(cx);
    let shown = texts(cx, handle);
    assert!(shown.contains(&Msg::SettingsAppCatchphrase.text(lang).to_owned()));
    assert!(shown.contains(
        &Msg::SettingsVersion.fmt(lang, &[("version", &env!("CARGO_PKG_VERSION").to_owned())])
    ));
    click(cx, handle, "terms");
    click(cx, handle, "privacy");
    click(cx, handle, "contact");
    let effects = calls.borrow().effects.clone();
    assert!(effects.contains(&"url:https://amiiby.com/apps/mawok/terms/".to_owned()));
    assert!(effects.contains(&"url:https://amiiby.com/apps/mawok/privacy/".to_owned()));
    assert!(effects.contains(&"url:https://amiiby.com/about/".to_owned()));
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    std::fs::write(dir.join("logs").join(crate::logging::FILE_NAME), "").unwrap();
    click(cx, handle, "log-reveal");
    assert!(
        calls
            .borrow()
            .effects
            .iter()
            .any(|effect| effect.starts_with("reveal:")
                && effect.ends_with(crate::logging::FILE_NAME))
    );
}

#[gpui_kit::test]
fn 今すぐバックアップすると_書いたか_もう書いてあったかを出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-backup-now");
    let calls = setup(cx, &dir);
    calls.borrow_mut().now = 1_800_000_000_000;
    configure(cx, |c| {
        c.text_window_always_on_top = !c.text_window_always_on_top
    });
    let handle = open(cx);
    click(cx, handle, "about");
    let lang = lang(cx);
    // 起動のときの定期のバックアップを消し、今の設定をまだバックアップしていない状態にする
    remove_backups(cx);
    click(cx, handle, "backup-now");
    assert!(shows(cx, handle, Msg::SettingsBackupDone.text(lang)));
    click(cx, handle, "backup-now");
    assert!(shows(cx, handle, Msg::SettingsBackupUnchanged.text(lang)));
}

#[gpui_kit::test]
fn 選んだバックアップに戻せる_今と同じバックアップは選べない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-restore");
    let calls = setup(cx, &dir);
    two_backups(cx, &calls);
    let handle = open(cx);
    click(cx, handle, "about");
    click(cx, handle, "backup-restore-open");
    let lang = lang(cx);
    assert!(asks(cx, handle, Msg::BackupRestoreTitle.text(lang)));
    // 新しい順。いちばん上は今と同じ設定なので選べない
    assert!(shows(cx, handle, Msg::BackupRestoreSame.text(lang)));
    assert_eq!(
        snapshot(cx, handle, "backup-restore").disabled(),
        Some(true)
    );
    click(cx, handle, ("backup", 0usize));
    assert_eq!(
        snapshot(cx, handle, "backup-restore").disabled(),
        Some(true)
    );
    click(cx, handle, ("backup", 1usize));
    assert_ne!(
        snapshot(cx, handle, "backup-restore").disabled(),
        Some(true)
    );
    click(cx, handle, "backup-restore");
    assert_eq!(saved(&dir).replacements[0].from, "old");
    // 閉じずに一覧を読み直し、戻せたことを出す
    assert!(shows(cx, handle, Msg::BackupRestored.text(lang)));
    // 戻した後の Enter は「閉じる」
    press(cx, handle, "enter");
    assert!(!asks(cx, handle, Msg::BackupRestoreTitle.text(lang)));
    // 開いている画面も戻した設定にする
    click(cx, handle, "copy");
    assert_eq!(replacement_rows(cx)[0].0, "old");
}

#[gpui_kit::test]
fn バックアップの一覧の_enter_は_選んでいれば戻し_選んでいなければ閉じない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-restore-enter");
    let calls = setup(cx, &dir);
    two_backups(cx, &calls);
    let handle = open(cx);
    click(cx, handle, "about");
    click(cx, handle, "backup-restore-open");
    let lang = lang(cx);
    press(cx, handle, "enter");
    assert!(asks(cx, handle, Msg::BackupRestoreTitle.text(lang)));
    assert_eq!(saved(&dir).replacements[0].from, "new");
    click(cx, handle, ("backup", 1usize));
    press(cx, handle, "enter");
    assert_eq!(saved(&dir).replacements[0].from, "old");
    assert!(shows(cx, handle, Msg::BackupRestored.text(lang)));
}

#[gpui_kit::test]
fn 表示言語の違うバックアップに戻すと_開いたままの窓も戻した言語で出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-restore-language");
    let calls = setup(cx, &dir);
    calls.borrow_mut().now = 1_800_000_000_000;
    configure(cx, |c| c.language = Language::En);
    cx.update(|cx| crate::settings_window::actions::back_up_now(cx).unwrap());
    calls.borrow_mut().now += 60_000;
    configure(cx, |c| c.language = Language::Ja);
    cx.update(|cx| crate::settings_window::actions::back_up_now(cx).unwrap());
    let handle = open(cx);
    click(cx, handle, "about");
    click(cx, handle, "backup-restore-open");
    assert!(asks(cx, handle, Msg::BackupRestoreTitle.text(Lang::Ja)));
    click(cx, handle, ("backup", 1usize));
    click(cx, handle, "backup-restore");
    assert!(shows(cx, handle, Msg::BackupRestored.text(Lang::En)));
    assert!(asks(cx, handle, Msg::BackupRestoreTitle.text(Lang::En)));
    assert!(shows(
        cx,
        handle,
        Msg::BackupRestoreDescription.text(Lang::En)
    ));
    assert!(!shows(
        cx,
        handle,
        Msg::BackupRestoreDescription.text(Lang::Ja)
    ));
}

#[gpui_kit::test]
fn バックアップに戻せなければ_画面の行も元の設定に戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-restore-failed");
    let calls = setup(cx, &dir);
    two_backups(cx, &calls);
    let handle = open(cx);
    click(cx, handle, "about");
    click(cx, handle, "backup-restore-open");
    click(cx, handle, ("backup", 1usize));
    let file = directory(cx).join("replacements.toml");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    click(cx, handle, "backup-restore");
    cx.run_until_parked();
    assert_eq!(config(cx, |c| c.replacements[0].from.clone()), "new");
    assert_eq!(replacement_rows(cx)[0].0, "new");
}

#[gpui_kit::test]
fn バックアップが無ければ_無いことを出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-restore-empty");
    setup(cx, &dir);
    let handle = open(cx);
    remove_backups(cx);
    click(cx, handle, "about");
    click(cx, handle, "backup-restore-open");
    let lang = lang(cx);
    assert!(shows(cx, handle, Msg::BackupRestoreEmpty.text(lang)));
}

/// 置き換え辞書の違う2つのバックアップを書く。新しいほうが今の設定
fn two_backups(cx: &mut TestAppContext, calls: &std::cell::RefCell<super::Calls>) {
    calls.borrow_mut().now = 1_800_000_000_000;
    configure(cx, |c| c.replacements = vec![replacement("old", "x")]);
    cx.update(|cx| crate::settings_window::actions::back_up_now(cx).unwrap());
    calls.borrow_mut().now += 60_000;
    configure(cx, |c| c.replacements = vec![replacement("new", "y")]);
    cx.update(|cx| crate::settings_window::actions::back_up_now(cx).unwrap());
}

/// 起動のときに書いた定期のバックアップを消す
fn remove_backups(cx: &mut TestAppContext) {
    let dir = cx.update(|cx| crate::backup::dir(cx));
    let _ = std::fs::remove_dir_all(dir);
}

// --- 設定の保存先 ---

/// フォルダーの窓で dir を選んだときと同じに、保存先を替える
fn pick_folder(cx: &mut TestAppContext, handle: AnyWindowHandle, dir: &std::path::Path) {
    let view = view(cx);
    on(cx, handle, |window, cx| {
        view.update(cx, |view, cx| {
            view.look_into(Some(dir.to_owned()), None, window, cx)
        })
    });
}

#[gpui_kit::test]
fn 今の保存先を出し_既定のままなら既定に戻すを出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-folder");
    setup(cx, &dir);
    let handle = open(cx);
    let path = dir.join("config");
    assert!(shows(cx, handle, &path.display().to_string()));
    assert!(!exists(cx, handle, "settings-folder-reset"));
}

#[gpui_kit::test]
fn 設定の無いフォルダーを選ぶと_聞かずにこのデバイスの設定で替え_あるフォルダーでは聞く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-folder-change");
    setup(cx, &dir);
    configure(cx, |c| c.replacements = vec![replacement("mine", "x")]);
    let handle = open(cx);
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    pick_folder(cx, handle, &empty);
    assert!(!exists(cx, handle, "settings-folder-pending"));
    assert_eq!(directory(cx), empty);
    assert!(mawok_core::settings_files::exists_in(&empty));
    assert_eq!(saved(&dir).replacements[0].from, "mine");
    assert!(exists(cx, handle, "settings-folder-reset"));
    // 設定のあるフォルダーを選ぶと聞き、選んだほうで替える
    let other = dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("settings.toml"), "language = \"en\"\n").unwrap();
    pick_folder(cx, handle, &other);
    let lang = lang(cx);
    assert!(asks(
        cx,
        handle,
        Msg::SettingsFolderHasSettingsTitle.text(lang)
    ));
    click(cx, handle, "settings-folder-use-existing");
    assert_eq!(directory(cx), other);
    assert_eq!(config(cx, |c| c.language), mawok_core::config::Language::En);
    assert_eq!(config(cx, |c| c.replacements.len()), 0);
}

#[gpui_kit::test]
fn 今の設定を読めていなければ_替えた先の設定の上書きを選ばせない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-folder-not-loaded");
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(dir.join("config/settings.toml"), "theme = \n").unwrap();
    setup(cx, &dir);
    let handle = open(cx);
    let other = dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("settings.toml"), "text_font_size = 25\n").unwrap();
    pick_folder(cx, handle, &other);
    assert!(exists(cx, handle, "settings-folder-use-existing"));
    assert!(!exists(cx, handle, "settings-folder-overwrite"));
}

#[gpui_kit::test]
fn 設定を閉じている間に保存先を替えられなければ_次に開いたときに出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-folder-failed");
    setup(cx, &dir);
    cx.update(|cx| {
        crate::windows::folder_failed(mawok_core::error_codes::SETTINGS_FILE_NOT_READ, cx)
    });
    let lang = lang(cx);
    let message = mawok_core::ui::errors::settings_folder_problem(
        mawok_core::error_codes::SETTINGS_FILE_NOT_READ,
        lang,
    );
    let handle = open(cx);
    assert!(shows(cx, handle, &message));
}

// --- テキストウィンドウとのつながり ---

#[gpui_kit::test]
fn 書きかけのテキストウィンドウで設定のキーを押すと_テキストウィンドウを出したまま設定が開く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-from-text-window");
    let calls = setup(cx, &dir);
    toggle(cx);
    let draft_window = text_window(cx).unwrap();
    on(cx, draft_window, |window, cx| window.input("書きかけ", cx));
    press(cx, draft_window, &primary(","));
    let settings_window = cx
        .update(|cx| windows::settings_window(cx))
        .expect("settings opened");
    assert_eq!(text_window(cx), Some(draft_window));
    assert!(calls.borrow().copies.is_empty());
    press(cx, settings_window, "escape");
    assert_eq!(text_window(cx), Some(draft_window));
    assert_eq!(text(cx), "書きかけ");
}

#[gpui_kit::test]
fn 一覧を開いている間も設定のキーで_一覧を閉じて設定を開閉する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-from-palette");
    setup(cx, &dir);
    copy(cx, "履歴");
    let draft_window = text_window(cx).unwrap();
    on(cx, draft_window, |window, cx| window.input("書きかけ", cx));
    for key in ["k", "r"] {
        press(cx, draft_window, &primary(key));
        assert!(palette_open(cx), "{key}");
        press(cx, draft_window, &primary(","));
        assert!(!palette_open(cx), "{key}");
        assert!(cx.update(|cx| windows::settings_window(cx)).is_some());
        // 設定を開いている間に一覧を開いても、同じキーで設定を閉じる
        press(cx, draft_window, &primary(key));
        assert!(palette_open(cx), "{key}");
        press(cx, draft_window, &primary(","));
        assert!(!palette_open(cx), "{key}");
        assert!(cx.update(|cx| windows::settings_window(cx)).is_none());
    }
    assert_eq!(text_window(cx), Some(draft_window));
    assert_eq!(text(cx), "書きかけ");
}

#[gpui_kit::test]
fn テキストウィンドウを隠した状態でトレイから開くと_閉じてもテキストウィンドウは出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-from-tray");
    setup(cx, &dir);
    let handle = open(cx);
    press(cx, handle, "escape");
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 設定を開いた後に出したテキストウィンドウは_設定を閉じても出たまま_隠したら設定を閉じても出さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-hotkey-after");
    setup(cx, &dir);
    open(cx);
    toggle(cx);
    assert!(text_window(cx).is_some());
    cx.update(windows::close_settings);
    cx.run_until_parked();
    assert!(text_window(cx).is_some());
    let handle = open(cx);
    let draft_window = text_window(cx).unwrap();
    press(cx, draft_window, "escape");
    cx.run_until_parked();
    assert!(text_window(cx).is_none());
    press(cx, handle, "escape");
    cx.run_until_parked();
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 設定を開いたままテキストウィンドウで設定のキーを押すと_設定が閉じる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-toggle");
    setup(cx, &dir);
    open(cx);
    toggle(cx);
    let draft_window = text_window(cx).unwrap();
    press(cx, draft_window, &primary(","));
    assert!(!settings_shown(cx));
    assert!(text_window(cx).is_some());
}

#[gpui_kit::test]
fn 開いたまま設定を閉じると_第三者のソフトウェアの窓も閉じる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-licenses-close");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "about");
    click(cx, handle, "licenses-show");
    assert!(cx.update(|cx| cx.global::<windows::Windows>().licenses.is_some()));
    press(cx, handle, "escape");
    assert!(cx.update(|cx| cx.global::<windows::Windows>().licenses.is_none()));
}

// --- キーボードだけでの操作 ---

#[gpui_kit::test]
fn 分類は上下キーで移り_enterかspaceで切り替える(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-keyboard-category");
    setup(cx, &dir);
    let handle = open(cx);
    assert!(tab_to(cx, handle, "category-general"));
    press(cx, handle, "down");
    assert_eq!(snapshot(cx, handle, "category-keys").focused(), Some(true));
    // 移っただけでは切り替えない
    assert_eq!(
        snapshot(cx, handle, "category-general").selected(),
        Some(true)
    );
    press(cx, handle, "enter");
    assert_eq!(snapshot(cx, handle, "category-keys").selected(), Some(true));
    assert!(exists(cx, handle, "text-window-keys"));
    press(cx, handle, "up");
    press(cx, handle, "space");
    assert_eq!(
        snapshot(cx, handle, "category-general").selected(),
        Some(true)
    );
}

#[gpui_kit::test]
fn 分類の一覧にはtabで1回だけ止まる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-category-tab-stop");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "category-draft");
    assert!(tab_to(cx, handle, "category-draft"));
    press(cx, handle, "tab");
    let focused: Vec<_> = Category::ALL
        .into_iter()
        .map(Category::id)
        .filter(|id| snapshot(cx, handle, format!("category-{id}")).focused() == Some(true))
        .collect();
    assert!(focused.is_empty(), "{focused:?}");
    // 逆向きに戻ると、選んでいる分類に止まる
    press(cx, handle, "shift-tab");
    assert_eq!(snapshot(cx, handle, "category-draft").focused(), Some(true));
}

#[gpui_kit::test]
fn 入力欄にいる間に分類をマウスで切り替えると_欄からフォーカスを外し_tabで見えている項目へ移る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-mouse-category");
    setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "draft");
    type_into(cx, handle, font_family, "Mono");
    click(cx, handle, "copy");
    let view = view(cx);
    let left_in_field = on(cx, handle, |window, cx| {
        font_family(view.read(cx), cx).is_focused(window)
    });
    assert!(!left_in_field);
    // 離れたときに打った値は保存してある
    assert_eq!(saved(&dir).text_font_family, "Mono");
    assert_eq!(snapshot(cx, handle, "category-copy").focused(), Some(true));
    assert!(tab_to(cx, handle, "exclude-history-switch"));
}

#[gpui_kit::test]
fn このアプリについてのリンクはtabで移り_enterでブラウザーで開く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-keyboard-link");
    let calls = setup(cx, &dir);
    let handle = open(cx);
    click(cx, handle, "about");
    assert!(tab_to(cx, handle, "terms"));
    press(cx, handle, "enter");
    assert!(
        calls
            .borrow()
            .effects
            .iter()
            .any(|effect| effect.starts_with("url:") && effect.contains("terms"))
    );
}

#[gpui_kit::test]
fn 定型文の行はtabで移り_spaceで開いて名前と本文の欄を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-keyboard-snippet");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("挨拶", "こんにちは")]);
    let handle = open(cx);
    click(cx, handle, "snippets");
    let key = snippet_key(cx, 0);
    assert!(tab_to(cx, handle, ("snippet-toggle", key)));
    assert_eq!(
        snapshot(cx, handle, ("snippet-toggle", key)).expanded(),
        Some(false)
    );
    press(cx, handle, "space");
    assert_eq!(
        snapshot(cx, handle, ("snippet-toggle", key)).expanded(),
        Some(true)
    );
    assert!(exists(cx, handle, ("snippet-fields", key)));
}

#[gpui_kit::test]
fn バックアップの選択肢はtabで移り_spaceで選ぶ(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-settings-keyboard-backup");
    let calls = setup(cx, &dir);
    two_backups(cx, &calls);
    let handle = open(cx);
    click(cx, handle, "about");
    click(cx, handle, "backup-restore-open");
    assert_eq!(
        snapshot(cx, handle, "backup-restore").disabled(),
        Some(true)
    );
    assert!(tab_to(cx, handle, ("backup", 1usize)));
    press(cx, handle, "space");
    assert_eq!(
        snapshot(cx, handle, ("backup", 1usize)).checked(),
        Some(true)
    );
    assert_ne!(
        snapshot(cx, handle, "backup-restore").disabled(),
        Some(true)
    );
}

#[gpui_kit::test]
fn 設定のメニューは_enter_でも_space_でも開いたままになる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-settings-menu-keys");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "1")]);
    let handle = open(cx);
    let key = snippet_key(cx, 0);
    let buttons: [(&str, gpui_kit::ElementId); 2] = [
        ("category-general", "clear-text-after-select".into()),
        ("category-snippets", ("snippet-menu", key).into()),
    ];
    for (category, id) in buttons {
        click(cx, handle, category);
        assert!(tab_to(cx, handle, id.clone()), "{id:?}");
        for open_key in ["enter", "space"] {
            press(cx, handle, open_key);
            assert!(exists(cx, handle, "popup-menu"), "{id:?} {open_key}");
            press(cx, handle, "escape");
            assert!(!exists(cx, handle, "popup-menu"), "{id:?} {open_key}");
            assert_eq!(snapshot(cx, handle, id.clone()).focused(), Some(true));
        }
    }
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn 表示言語を変えると_アプリのメニューもその言語に替わる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-app-menu-language");
    setup(cx, &dir);
    for (language, edit) in [(Language::Ja, "編集"), (Language::En, "Edit")] {
        cx.update(|cx| settings::update(cx, |c| c.language = language).unwrap());
        let menus = cx.update(|cx| cx.get_menus()).unwrap();
        let names: Vec<_> = menus.iter().map(|menu| menu.name.to_string()).collect();
        assert_eq!(names, ["Mawok", edit]);
    }
}
