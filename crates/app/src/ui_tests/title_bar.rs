use super::setup;
use crate::{
    draft::{self, DraftState},
    windows::{self, Windows},
};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Decorations, TestAppContext, test::TestWindowExt as _,
};
use mawok_core::test_support::TempDir;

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
