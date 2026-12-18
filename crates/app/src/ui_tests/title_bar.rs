use super::setup;
use crate::{
    draft::{self, DraftState},
    windows::{self, Windows},
};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Decorations, Modifiers, MouseButton, TestAppContext,
    VisualTestContext, point, px, test::TestWindowExt as _,
};
use mawok_core::test_support::TempDir;
use std::time::Duration;

#[gpui_kit::test]
fn 装飾に応じて四つの窓のタイトルバーを出し分ける(cx: &mut TestAppContext) {
    let dir = TempDir::new("title-bars");
    setup(cx, &dir);
    let lang = cx.update(|cx| crate::settings::lang(cx));
    for (kind, title) in [
        (0, "Mawok"),
        (1, lang.settings_title()),
        (2, lang.manual()),
        (3, lang.licenses_title()),
    ] {
        cx.update(|cx| match kind {
            0 => draft::toggle(cx),
            1 => windows::open_settings(cx, None),
            2 => windows::open_manual(cx),
            _ => windows::open_licenses(cx),
        });
        cx.run_until_parked();
        let handle: AnyWindowHandle = cx.update(|cx| match kind {
            0 => cx.global::<DraftState>().window.unwrap(),
            1 => windows::settings_window(cx).unwrap(),
            2 => cx.global::<Windows>().manual.as_ref().unwrap().0,
            _ => cx.global::<Windows>().licenses.as_ref().unwrap().0,
        });
        cx.simulate_window_decorations_change(
            handle,
            Decorations::Client {
                tiling: Default::default(),
            },
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("title-bar").is_some());
            assert!(
                gpui_kit::base::test_support::texts(window)
                    .iter()
                    .any(|text| text.text() == title)
            );
        })
        .unwrap();
        cx.simulate_window_decorations_change(handle, Decorations::Server);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("title-bar").is_none());
        })
        .unwrap();
    }
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn タイトルバーでテキストを残して隠し設定を閉じる(cx: &mut TestAppContext) {
    let dir = TempDir::new("title-bar-close");
    setup(cx, &dir);
    cx.update(draft::toggle);
    let handle: AnyWindowHandle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.simulate_window_decorations_change(
        handle,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    cx.update_window(handle, |_, window, cx| {
        window.input("hello", cx);
        window.render_frame(cx);
        window.click("close", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
    cx.update(draft::toggle);
    assert_eq!(
        cx.update(|cx| cx
            .global::<DraftState>()
            .input
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .to_owned()),
        "hello"
    );
    cx.update(|cx| windows::open_settings(cx, None));
    cx.run_until_parked();
    let settings = cx.update(|cx| windows::settings_window(cx).unwrap());
    cx.simulate_window_decorations_change(
        settings,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.click("close", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| windows::settings_window(cx).is_none()));
}

#[gpui_kit::test]
fn タイトルバーで動かしている間はフォーカスが外れても隠さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("title-bar-move");
    setup(cx, &dir);
    cx.update(draft::toggle);
    let handle: AnyWindowHandle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.simulate_window_decorations_change(
        handle,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    let bar = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            // 題の文字の上（窓の操作のボタンから離れた所）
            let bounds = window.find("title-bar").bounds();
            point(bounds.origin.x + px(60.), bounds.center().y)
        })
        .unwrap();
    // 押して動かすと、TitleBar がデスクトップに窓の移動を頼み、動かす間、デスクトップはボタンを離した知らせを届けない。
    // テストの窓は移動を頼まれると止まるので、押したところまでを見る。前面でない窓（GNOME 46 が出した窓にフォーカスを
    // 渡さなかったとき）を押すと、押したことで前面になってから、動かす間にフォーカスが外れる
    let mut visual = VisualTestContext::from_window(handle, cx);
    visual.simulate_mouse_down(bar, MouseButton::Left, Modifiers::default());
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(handle, cx);
    visual.deactivate_window();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));

    // 動かし終えてフォーカスが戻った後に、ほかへ移ったら隠す
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(handle, cx);
    visual.deactivate_window();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
}

#[gpui_kit::test]
fn 動かし終えた後のポインターの動きで動かしている途中の扱いをやめる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("title-bar-move-end");
    setup(cx, &dir);
    cx.update(draft::toggle);
    let handle: AnyWindowHandle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.simulate_window_decorations_change(
        handle,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    let bar = cx
        .update_window(handle, |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let bounds = window.find("title-bar").bounds();
            point(bounds.origin.x + px(60.), bounds.center().y)
        })
        .unwrap();
    cx.run_until_parked();
    // 動かす間にフォーカスを外さないデスクトップでは、離した知らせも、フォーカスが戻る知らせも届かない
    let mut visual = VisualTestContext::from_window(handle, cx);
    visual.simulate_mouse_down(bar, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(bar, None, Modifiers::default());
    visual.deactivate_window();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
}
