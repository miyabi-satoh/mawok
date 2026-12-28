//! 読み上げ（VoiceOver・ナレーター・Orca）に渡す木と、フォーカスが移った先のスクロールのテスト。
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, base::test_support, test::TestWindowExt,
};
use mawok_core::{i18n::Lang, messages::Msg, test_support::TempDir};
use serde_json::Value;

use super::{
    click, config, configure, info, lang, on, open_settings, open_text_window, press, primary,
    setup, snippet,
};
use crate::{
    info_window::InfoKind,
    settings_window::{Category, general::clear_after_name},
    windows,
};

/// 読み上げに渡す木のノード。役割・名前・値
#[derive(Debug)]
struct Node {
    role: String,
    label: Option<String>,
    value: Option<String>,
    selected: Option<bool>,
    /// 支援技術から押せるか（VoiceOver の「押す」・AXPress）
    pressable: bool,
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
                selected: node["aria"]["selected"].as_bool(),
                pressable: node["aria"]["on_action"]
                    .as_array()
                    .is_some_and(|actions| actions.iter().any(|action| action == "Click")),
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
            "Tab",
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
            // タブとダイアログの名前は、OS に渡すときに中の文から補われない
            || (!node.role.contains("Dialog") && node.role != "Tab" && !node.texts.is_empty());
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
    // 役割のない要素は読み上げの木に入らず、名前を付けても読まれない。並べ替えのつまみは、マウスでだけ使う
    let unread: Vec<_> = cx
        .update_window(handle, |_, window, _| {
            test_support::snapshots(window)
                .into_iter()
                .filter(|e| e.label().is_some() && e.role().is_none())
                .map(|e| format!("{:?}", e.path().last()))
                .filter(|id| !id.contains("snippet-grip"))
                .collect()
        })
        .unwrap();
    assert!(
        unread.is_empty(),
        "{name}: 名前だけで役割がない要素 {unread:?}"
    );
    let missing: Vec<_> = shown
        .iter()
        .map(|text| text.text().trim())
        .filter(|text| !text.is_empty() && !spoken.iter().any(|value| value.contains(text)))
        .collect();
    assert!(missing.is_empty(), "{name}: 読み上げに出ない文 {missing:?}");
}

#[gpui_kit::test]
fn どの窓でも部品に名前があり文が読み上げに出る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y");
    setup(cx, &dir);
    let draft = open_text_window(cx);
    check(cx, draft, "テキストウィンドウ");

    let settings = open_settings(cx);
    for category in Category::ALL {
        click(cx, settings, format!("category-{}", category.id()));
        check(cx, settings, category.id());
    }
    cx.update(|cx| {
        // 一覧は配る形のビルドにだけ入る
        cx.set_global(crate::info_window::LicenseData(Some(info::LICENSES.into())));
        windows::open_manual(cx);
        windows::open_licenses(cx);
    });
    cx.run_until_parked();
    let manual = info::window(cx, InfoKind::Manual).unwrap();
    let licenses = info::window(cx, InfoKind::Licenses).unwrap();
    check(cx, manual, "使い方");
    // リンクのある文は、選ぶ部品とリンクを押す部品を重ねて描く。読み上げには1回だけ渡す
    let mut values: Vec<_> = nodes(cx, manual)
        .into_iter()
        .filter_map(|node| node.value)
        .filter(|value| value.chars().count() > 20)
        .collect();
    let count = values.len();
    assert!(count > 0);
    values.sort();
    values.dedup();
    assert_eq!(values.len(), count, "使い方: 2回読まれる文がある");
    // 同じ条文を持つ2つを開く。ID が重なると、木を作るときに止まる
    for index in 0..2usize {
        click(cx, licenses, ("license-toggle", index));
    }
    cx.run_until_parked();
    check(cx, licenses, "第三者のソフトウェア");
}

/// 押したときの処理が無いボタンは、支援技術に「押せる」と伝わらない。メニューを開くボタンで起きやすい
#[gpui_kit::test]
fn メニューを開くボタンは支援技術から押せる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-menu-buttons");
    setup(cx, &dir);
    configure(cx, |c| c.snippets = vec![snippet("a", "1")]);
    let lang = lang(cx);
    let mut stuck = Vec::new();
    let mut look = |cx: &mut TestAppContext, handle, name: &str| {
        let nodes = nodes(cx, handle);
        let button = nodes
            .iter()
            .find(|node| node.role == "Button" && node.label.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("ボタン「{name}」が無い {nodes:?}"));
        if !button.pressable {
            stuck.push(name.to_owned());
        }
    };

    let draft = open_text_window(cx);
    look(cx, draft, Msg::DraftMenu.text(lang));

    let settings = open_settings(cx);
    click(cx, settings, "category-general");
    let clear_after = Msg::SettingsSelectValue.fmt(
        lang,
        &[
            ("label", &Msg::SettingsClearTextAfter.text(lang)),
            (
                "value",
                &clear_after_name(config(cx, |c| c.clear_text_after), lang),
            ),
        ],
    );
    look(cx, settings, &clear_after);
    click(cx, settings, "category-snippets");
    let row_menu = Msg::SettingsRowMenu.fmt(lang, &[("name", &"a")]);
    look(cx, settings, &row_menu);
    assert!(stuck.is_empty(), "支援技術から押せないボタン {stuck:?}");
}

#[gpui_kit::test]
fn 使い方の見出しは段の付いた見出しとして出る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-headings");
    setup(cx, &dir);
    let handle = info::open(cx, InfoKind::Manual);
    let headings = nodes(cx, handle)
        .into_iter()
        .filter(|node| node.role == format!("{:?}", crate::info_window::HEADING))
        .count();
    assert!(headings >= 10, "{headings}");
}

/// 役割が `role` のノードの名前
fn labels(nodes: &[Node], role: &str) -> Vec<String> {
    nodes
        .iter()
        .filter(|node| node.role == role)
        .filter_map(|node| node.label.clone())
        .collect()
}

#[gpui_kit::test]
fn 目次と表と一覧は名前の付いた群として出る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-groups");
    setup(cx, &dir);
    let manual = info::open(cx, InfoKind::Manual);
    let groups = labels(&nodes(cx, manual), "Group");
    let lang = lang(cx);
    for name in [Msg::ManualContents, Msg::ManualTable] {
        let name = name.text(lang);
        assert!(
            groups.iter().any(|label| label == name),
            "群「{name}」が無い {groups:?}"
        );
    }

    let draft = open_text_window(cx);
    let name = Msg::SnippetsList.text(lang);
    assert!(!labels(&nodes(cx, draft), "Group").contains(&name.to_owned()));
    press(cx, draft, &primary("k"));
    let groups = labels(&nodes(cx, draft), "Group");
    assert_eq!(
        groups.iter().filter(|label| *label == name).count(),
        1,
        "{groups:?}"
    );
}

#[gpui_kit::test]
fn 設定の分類は選んだ1つだけを選んだタブとして出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-tabs");
    setup(cx, &dir);
    let settings = open_settings(cx);
    let lang = lang(cx);
    for category in Category::ALL {
        click(cx, settings, format!("category-{}", category.id()));
        let mut tabs: Vec<_> = nodes(cx, settings)
            .into_iter()
            .filter(|node| node.role == "Tab")
            .map(|node| (node.label.unwrap_or_default(), node.selected))
            .collect();
        let mut expected: Vec<_> = Category::ALL
            .into_iter()
            .map(|each| {
                (
                    each.label().text(lang).to_owned(),
                    Some(each.id() == category.id()),
                )
            })
            .collect();
        // 木のノードは画面の順に並ばない
        tabs.sort();
        expected.sort();
        assert_eq!(tabs, expected);
    }
}

#[gpui_kit::test]
fn 既定から変えた設定の印は名前の付いた画像として出る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-a11y-modified");
    setup(cx, &dir);
    let settings = open_settings(cx);
    let name = Msg::SettingsModified.text(lang(cx)).to_owned();
    assert!(!labels(&nodes(cx, settings), "Image").contains(&name));
    configure(cx, |c| {
        c.text_window_always_on_top = !c.text_window_always_on_top
    });
    assert!(labels(&nodes(cx, settings), "Image").contains(&name));
}

#[gpui_kit::test]
fn 確認のダイアログに名前があり英語のままの閉じるボタンが無い(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-a11y-dialog");
    setup(cx, &dir);
    let handle = open_settings(cx);
    on(cx, handle, |window, cx| {
        window.click("category-about", cx);
        window.render_frame(cx);
        window.click("backup-restore-open", cx);
    });
    let nodes = nodes(cx, handle);
    let title = Msg::BackupRestoreTitle.text(lang(cx));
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
        press(cx, handle, key);
        on(cx, handle, |window, cx| window.render_frame(cx));
        let hidden: Vec<_> = on(cx, handle, |window, cx| {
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
        });
        assert!(hidden.is_empty(), "{key} {index} 回目: {hidden:?}");
    }
}

#[gpui_kit::test]
fn tab_で移った先は見える所へスクロールする(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-a11y-reveal");
    setup(cx, &dir);
    let handle = open_settings(cx);
    for category in Category::ALL {
        click(cx, handle, format!("category-{}", category.id()));
        assert_tab_reveals(cx, handle, 25, "tab");
    }
    let licenses = info::open_licenses(cx, info::LICENSES);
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
    assert_tab_reveals(cx, handle, 17, "tab");
    let top = |cx: &mut TestAppContext| {
        on(cx, handle, |window, cx| {
            window.render_frame(cx);
            window.find("category-title").bounds().top()
        })
    };
    let revealed = top(cx);
    on(cx, handle, |window, cx| {
        window.scroll(
            "content-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(60.))),
            cx,
        )
    });
    let moved = top(cx);
    assert!(moved > revealed);
    assert_eq!(top(cx), moved);
}
