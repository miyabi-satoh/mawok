//! 読み上げ（VoiceOver・ナレーター・Orca）に渡す木と、フォーカスが移った先のスクロールのテスト。
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, base::test_support, test::TestWindowExt,
};
use mawok_core::{i18n::Lang, messages::Msg, test_support::TempDir};
use serde_json::Value;

use super::setup;
use crate::{
    draft::DraftState,
    settings_window::Category,
    windows::{self, Windows},
};

/// 読み上げに渡す木のノード。役割・名前・値
#[derive(Debug)]
struct Node {
    role: String,
    label: Option<String>,
    value: Option<String>,
    texts: Vec<String>,
}

fn nodes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Node> {
    let json = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.debug_a11y_tree_json()
        })
        .unwrap()
        .expect("the accessibility tree is built (.cargo/config.toml)");
    let tree: Value = serde_json::from_str(&json).unwrap();
    let all = tree["nodes"].as_object().unwrap();
    let string = |node: &Value, key: &str| node["aria"][key].as_str().map(str::to_owned);
    fn values(all: &serde_json::Map<String, Value>, node: &Value, out: &mut Vec<String>) {
        for child in node["children"].as_array().into_iter().flatten() {
            let child = &all[child.as_str().unwrap()];
            for key in ["label", "value"] {
                out.extend(child["aria"][key].as_str().map(str::to_owned));
            }
            values(all, child, out);
        }
    }
    all.values()
        .map(|node| {
            let mut texts = Vec::new();
            values(all, node, &mut texts);
            Node {
                role: string(node, "role").unwrap_or_default(),
                label: string(node, "label"),
                value: string(node, "value"),
                texts,
            }
        })
        .collect()
}

/// 押す・入れるものに名前があり、画面に出ている文がすべて木にあること
fn check(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let nodes = nodes(cx, handle);
    for node in &nodes {
        let control = [
            "Button",
            "Switch",
            "TextInput",
            "MultilineTextInput",
            "RadioButton",
            "CheckBox",
            "Link",
            "Dialog",
            "AlertDialog",
            "Heading",
            "DocSubtitle",
        ]
        .contains(&node.role.as_str());
        let named = node.label.as_ref().is_some_and(|label| !label.is_empty())
            || (!node.role.contains("Dialog") && !node.texts.is_empty());
        assert!(!control || named, "{name}: 名前の無い部品 {node:?}");
    }
    let spoken: Vec<_> = nodes
        .iter()
        .flat_map(|node| [node.label.as_deref(), node.value.as_deref()])
        .flatten()
        .collect();
    let shown = cx
        .update_window(handle, |_, window, _| test_support::texts(window))
        .unwrap();
    let missing: Vec<_> = shown
        .iter()
        .map(|text| text.text().trim())
        .filter(|text| !text.is_empty() && !spoken.iter().any(|value| value.contains(text)))
        .collect();
    assert!(missing.is_empty(), "{name}: 読み上げに出ない文 {missing:?}");
}

fn open_settings(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(|cx| windows::open_settings(cx, None));
    cx.run_until_parked();
    cx.windows()[0]
}

#[gpui_kit::test]
fn どの窓でも部品に名前があり文が読み上げに出る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y");
    setup(cx, &dir);
    cx.update(crate::draft::show);
    cx.run_until_parked();
    let draft = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    check(cx, draft, "テキストウィンドウ");

    cx.update(|cx| windows::open_settings(cx, None));
    cx.run_until_parked();
    let settings = cx
        .windows()
        .into_iter()
        .find(|handle| *handle != draft)
        .unwrap_or_else(|| cx.windows()[0]);
    for category in Category::ALL {
        cx.update_window(settings, |_, window, cx| {
            window.click(format!("category-{}", category.id()), cx)
        })
        .unwrap();
        cx.run_until_parked();
        check(cx, settings, category.id());
    }
    cx.update(|cx| {
        // 一覧は配る形のビルドにだけ入る
        cx.set_global(crate::info_window::LicenseData(Some(
            super::info::LICENSES.into(),
        )));
        windows::open_manual(cx);
        windows::open_licenses(cx);
    });
    cx.run_until_parked();
    let (manual, licenses) = cx.update(|cx| {
        let windows = cx.global::<Windows>();
        (
            windows.manual.as_ref().unwrap().0,
            windows.licenses.as_ref().unwrap().0,
        )
    });
    check(cx, manual, "使い方");
    // 同じ条文を持つ2つを開く。ID が重なると、木を作るときに止まる
    for index in 0..2usize {
        cx.update_window(licenses, |_, window, cx| {
            window.click(("license-toggle", index), cx)
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.run_until_parked();
    check(cx, licenses, "第三者のソフトウェア");
}

#[gpui_kit::test]
fn 使い方の見出しは段の付いた見出しとして出る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-headings");
    setup(cx, &dir);
    cx.update(windows::open_manual);
    cx.run_until_parked();
    let handle = cx.update(|cx| cx.global::<Windows>().manual.as_ref().unwrap().0);
    let headings = nodes(cx, handle)
        .into_iter()
        .filter(|node| node.role == format!("{:?}", crate::info_window::HEADING))
        .count();
    assert!(headings >= 10, "{headings}");
}

#[gpui_kit::test]
fn 確認のダイアログに名前があり英語のままの閉じるボタンが無い(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-a11y-dialog");
    setup(cx, &dir);
    let handle = open_settings(cx);
    cx.update_window(handle, |_, window, cx| {
        window.click("category-about", cx);
        window.render_frame(cx);
        window.click("backup-restore-open", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let nodes = nodes(cx, handle);
    let title = cx.update(|cx| Msg::BackupRestoreTitle.text(crate::settings::lang(cx)));
    assert!(
        nodes
            .iter()
            .any(|node| node.role == "Dialog" && node.label.as_deref() == Some(title)),
        "{nodes:?}"
    );
    let close = Msg::CommonClose.text(Lang::En);
    assert!(
        !nodes
            .iter()
            .any(|node| node.role == "Button" && node.label.as_deref() == Some(close))
    );
}

/// Tab で移った先が、窓の中に見えているか
fn assert_tab_reveals(cx: &mut TestAppContext, handle: AnyWindowHandle, presses: usize, key: &str) {
    for index in 0..presses {
        cx.update_window(handle, |_, window, cx| window.press(key, cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
        let hidden: Vec<_> = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                let height = window.viewport_size().height;
                test_support::snapshots(window)
                    .into_iter()
                    .filter(|e| e.role().is_some() && e.focused() == Some(true))
                    .filter(|e| {
                        !e.visible()
                            || e.bounds().top() < gpui_kit::px(0.)
                            || e.bounds().bottom() > height
                    })
                    .map(|e| format!("{:?}", e.path().last()))
                    .collect()
            })
            .unwrap();
        assert!(hidden.is_empty(), "{key} {index} 回目: {hidden:?}");
    }
}

#[gpui_kit::test]
fn tab_で移った先は見える所へスクロールする(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-reveal");
    setup(cx, &dir);
    let handle = open_settings(cx);
    for category in Category::ALL {
        cx.update_window(handle, |_, window, cx| {
            window.click(format!("category-{}", category.id()), cx)
        })
        .unwrap();
        cx.run_until_parked();
        assert_tab_reveals(cx, handle, 25, "tab");
    }
    cx.update(|cx| {
        cx.set_global(crate::info_window::LicenseData(Some(
            super::info::LICENSES.into(),
        )));
        windows::open_licenses(cx);
    });
    cx.run_until_parked();
    let licenses = cx.update(|cx| cx.global::<Windows>().licenses.as_ref().unwrap().0);
    // 行が多く、1回描くのに時間がかかる。最後の行へ回り込む所と、端から続けて移る所を見る
    assert_tab_reveals(cx, licenses, 3, "shift-tab");
    assert_tab_reveals(cx, licenses, 5, "tab");
}

/// フォーカスが移ったときだけ送り、その後に利用者がほかの所へ送ったら戻さない
#[gpui_kit::test]
fn 送った後の手のスクロールを戻さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-keep");
    setup(cx, &dir);
    let handle = open_settings(cx);
    assert_tab_reveals(cx, handle, 22, "tab");
    let top = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("category-title").bounds().top()
        })
        .unwrap()
    };
    let revealed = top(cx);
    cx.update_window(handle, |_, window, cx| {
        window.scroll(
            "content-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(60.))),
            cx,
        )
    })
    .unwrap();
    cx.run_until_parked();
    let moved = top(cx);
    assert!(moved > revealed);
    assert_eq!(top(cx), moved);
}
