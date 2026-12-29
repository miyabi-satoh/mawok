use super::{
    SHADOW, activate, advance, client_decorations, frame, info, lang, lose_focus, on,
    open_settings, open_text_window, setup, text_window,
};
use crate::info_window::InfoKind;
use gpui_kit::{
    AnyWindowHandle, Decorations, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, Window, point, px, test::TestWindowExt as _,
};
use mawok_core::{messages::Msg, test_support::TempDir};
use std::time::Duration;

/// 題の文字の上（窓の操作のボタンから離れた所）
fn title_point(window: &mut Window) -> Point<Pixels> {
    let bounds = window.find("title-bar").bounds();
    point(bounds.origin.x + px(60.), bounds.center().y)
}

/// テキストウィンドウを出し、タイトルバーで左ボタンを押したところまで進める。`front` なら、押す前から前面にしておく。
/// 返すのは、窓と押した位置
fn dragging_bar(
    cx: &mut TestAppContext,
    dir: &TempDir,
    front: bool,
) -> (AnyWindowHandle, Point<Pixels>) {
    setup(cx, dir);
    let handle = open_text_window(cx);
    client_decorations(cx, handle);
    let bar = on(cx, handle, |window, cx| {
        if front {
            window.activate_window();
        }
        window.render_frame(cx);
        title_point(window)
    });
    VisualTestContext::from_window(handle, cx).simulate_mouse_down(
        bar,
        MouseButton::Left,
        Modifiers::default(),
    );
    (handle, bar)
}

/// 窓を前面にして描き、大きさの変更が始まる右下の角を返す。影のある OS では、画面を描く範囲の外（影の側）にする
fn bottom_right_edge(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Point<Pixels> {
    on(cx, handle, |window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let offset = px(if SHADOW > 0. { 2. } else { -1. });
        frame(window).bottom_right() + point(offset, offset)
    })
}

#[gpui_kit::test]
fn 装飾に応じて四つの窓のタイトルバーを出し分ける(cx: &mut TestAppContext) {
    let dir = TempDir::new("title-bars");
    setup(cx, &dir);
    let lang = lang(cx);
    for (kind, title) in [
        (0, "Mawok"),
        (1, lang.settings_title()),
        (2, lang.manual()),
        (3, Msg::LicensesTitle.text(lang)),
    ] {
        let handle = match kind {
            0 => open_text_window(cx),
            1 => open_settings(cx),
            2 => info::open(cx, InfoKind::Manual),
            _ => info::open(cx, InfoKind::Licenses),
        };
        client_decorations(cx, handle);
        on(cx, handle, |window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("title-bar").is_some());
            assert!(
                gpui_kit::base::test_support::texts(window)
                    .iter()
                    .any(|text| text.text() == title)
            );
        });
        cx.simulate_window_decorations_change(handle, Decorations::Server);
        on(cx, handle, |window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("title-bar").is_none());
        });
    }
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn タイトルバーでテキストを残して隠し設定を閉じる(cx: &mut TestAppContext) {
    let dir = TempDir::new("title-bar-close");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    client_decorations(cx, handle);
    on(cx, handle, |window, cx| {
        window.input("hello", cx);
        window.render_frame(cx);
        window.click("close", cx);
    });
    assert!(text_window(cx).is_none());
    open_text_window(cx);
    assert_eq!(super::text(cx), "hello");
    let settings = open_settings(cx);
    client_decorations(cx, settings);
    on(cx, settings, |window, cx| {
        window.render_frame(cx);
        window.click("close", cx);
    });
    assert!(!super::settings_shown(cx));
}

#[gpui_kit::test]
fn タイトルバーで動かしている間はフォーカスが外れても隠さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("title-bar-move");
    // 押して動かすと、TitleBar がデスクトップに窓の移動を頼み、動かす間、デスクトップはボタンを離した知らせを届けない。
    // テストの窓は移動を頼まれると止まるので、押したところまでを見る。前面でない窓（GNOME 46 が出した窓にフォーカスを
    // 渡さなかったとき）を押すと、押したことで前面になってから、動かす間にフォーカスが外れる
    let (handle, _) = dragging_bar(cx, &dir, false);
    activate(cx, handle);
    lose_focus(cx, handle);
    assert!(text_window(cx).is_some());

    // 動かし終えてフォーカスが戻った後に、ほかへ移ったら隠す
    activate(cx, handle);
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 動かし終えた後のポインターの動きで動かしている途中の扱いをやめる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("title-bar-move-end");
    // 動かす間にフォーカスを外さないデスクトップでは、離した知らせも、フォーカスが戻る知らせも届かない
    let (handle, bar) = dragging_bar(cx, &dir, true);
    let mut visual = VisualTestContext::from_window(handle, cx);
    visual.simulate_mouse_move(bar, None, Modifiers::default());
    visual.deactivate_window();
    advance(cx, Duration::from_millis(150));
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 端で大きさを変えている間はフォーカスが外れても隠さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("frame-resize");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    client_decorations(cx, handle);
    let edge = bottom_right_edge(cx, handle);
    VisualTestContext::from_window(handle, cx).simulate_mouse_down(
        edge,
        MouseButton::Left,
        Modifiers::default(),
    );
    lose_focus(cx, handle);
    assert!(text_window(cx).is_some());

    // 変え終えてフォーカスが戻った後に、ほかへ移ったら隠す
    activate(cx, handle);
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 端を押して離した後は_フォーカスが外れたら隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("frame-release");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    client_decorations(cx, handle);
    let edge = bottom_right_edge(cx, handle);
    let mut visual = VisualTestContext::from_window(handle, cx);
    visual.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(edge, MouseButton::Left, Modifiers::default());
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 端でない所を押した後は_フォーカスが外れたら隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("frame-content");
    setup(cx, &dir);
    let handle = open_text_window(cx);
    client_decorations(cx, handle);
    let middle = on(cx, handle, |window, cx| {
        window.activate_window();
        window.render_frame(cx);
        frame(window).center()
    });
    VisualTestContext::from_window(handle, cx).simulate_mouse_down(
        middle,
        MouseButton::Left,
        Modifiers::default(),
    );
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}
