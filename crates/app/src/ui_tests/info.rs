//! 使い方と第三者のソフトウェアの窓のテスト。src/routes/manual・licenses の page.svelte.test.ts と、
//! Windows の E2E（e2e/tests/settings-licenses）のうち、OS によらないものを移した
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, TestAppContext, Window, test::TestWindowExt,
};
use mawok_core::{draft_keys::Platform, i18n::Lang, messages::Msg, test_support::TempDir};

use super::setup;
use crate::{
    info_window::{self, Block, InfoKind, LicenseData, Link},
    settings,
    windows::{self, Windows},
};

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

fn texts(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        gpui_kit::base::test_support::texts(window)
            .into_iter()
            .map(|text| text.text().to_owned())
            .collect()
    })
}

fn window(cx: &mut TestAppContext, kind: InfoKind) -> Option<AnyWindowHandle> {
    cx.update(|cx| {
        let windows = cx.try_global::<Windows>()?;
        match kind {
            InfoKind::Manual => windows.manual.as_ref().map(|(handle, _)| *handle),
            InfoKind::Licenses => windows.licenses.as_ref().map(|(handle, _)| *handle),
        }
    })
}

fn open(cx: &mut TestAppContext, kind: InfoKind) -> AnyWindowHandle {
    cx.update(|cx| match kind {
        InfoKind::Manual => windows::open_manual(cx),
        InfoKind::Licenses => windows::open_licenses(cx),
    });
    cx.run_until_parked();
    window(cx, kind).expect("window opened")
}

fn primary(key: &str) -> String {
    super::settings::primary(key)
}

// --- 使い方 ---

#[test]
fn 本文はキーをキーごとのキーキャップにし_日本語の行送りを詰める() {
    let manual = info_window::parse_manual(
        "# 題\n\n## 節\n\n`Cmd+Enter` を押します。\n続けて書きます。\nThen\nmore.\n\n[節](#節) へ。\n",
    );
    assert_eq!(manual.title, "題");
    assert_eq!(manual.sections, ["節"]);
    let Block::Paragraph(runs) = &manual.blocks[1] else {
        panic!("{:?}", manual.blocks)
    };
    let keys: Vec<_> = runs
        .iter()
        .filter(|run| run.key)
        .map(|run| run.text.trim().to_owned())
        .collect();
    assert_eq!(keys, ["Cmd", "Enter"]);
    // 約物の後の改行は詰め、欧文どうしの改行は空白にする
    let text = info_window::plain(runs);
    assert!(
        text.ends_with("を押します。続けて書きます。Then more."),
        "{text}"
    );
    let Block::Paragraph(runs) = &manual.blocks[2] else {
        panic!()
    };
    assert_eq!(runs[0].link, Some(Link::Section(0)));
}

/// 本文の文字を、ブロックをまたいでつなぐ
fn all_text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Section { title, .. } => out.push_str(title),
            Block::Heading(runs) | Block::Paragraph(runs) => {
                out.push_str(&info_window::plain(runs))
            }
            Block::List { items, .. } => {
                items.iter().for_each(|item| out.push_str(&all_text(item)))
            }
            Block::Table { head, rows } => head
                .iter()
                .chain(rows.iter().flatten())
                .for_each(|cell| out.push_str(&info_window::plain(cell))),
            Block::Code(code) => out.push_str(code),
        }
        out.push('\n');
    }
    out
}

#[test]
fn 開いた_os_の書き分けだけを出す() {
    let mac = all_text(&info_window::manual(Lang::Ja, Platform::MacOs).blocks);
    let windows = all_text(&info_window::manual(Lang::Ja, Platform::Windows).blocks);
    let linux = all_text(&info_window::manual(Lang::Ja, Platform::Linux).blocks);
    assert!(mac.contains("メニューバー"));
    assert!(!windows.contains("メニューバー"));
    assert!(windows.contains("システム トレイ"));
    // Linux だけの節（ホットキーを割り当てる）
    assert!(linux.contains("mawok --toggle"));
    assert!(!mac.contains("mawok --toggle"));
    // 書き分けの印は本文に残さない
    for text in [&mac, &windows, &linux] {
        assert!(!text.contains("{macos:"));
        assert!(!text.contains(":::"));
    }
}

#[gpui_kit::test]
fn 使い方は目次と本文を出し_目次から節へ移り_esc_で閉じる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("gpui-manual");
    setup(cx, &dir);
    let handle = open(cx, InfoKind::Manual);
    let lang = cx.update(|cx| settings::lang(cx));
    let manual = info_window::manual(lang, Platform::current());
    let shown = texts(cx, handle);
    assert!(shown.contains(&manual.title));
    for section in &manual.sections {
        assert!(
            shown.iter().filter(|text| *text == section).count() >= 2,
            "{section}"
        );
    }
    let last = manual.sections.len() - 1;
    let top = |cx: &mut TestAppContext| {
        on(cx, handle, |window, cx| {
            window.render_frame(cx);
            window.find(("manual-section", last)).bounds().origin.y
        })
    };
    let before = top(cx);
    on(cx, handle, |window, cx| {
        window.click(("manual-toc-item", last), cx)
    });
    // 本文も、押した節まで動く
    assert!(top(cx) < before);
    let selected = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.find(("manual-toc-item", last)).selected()
    });
    assert_eq!(selected, Some(true));
    // もう一度開いても2つ目は出さない
    assert_eq!(open(cx, InfoKind::Manual), handle);
    on(cx, handle, |window, cx| window.press("escape", cx));
    assert!(window(cx, InfoKind::Manual).is_none());
}

#[gpui_kit::test]
fn 開いたまま表示言語を変えると_本文と目次がその言語に替わる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("gpui-manual-language");
    setup(cx, &dir);
    cx.update(|cx| {
        settings::update(cx, |c| c.language = mawok_core::config::Language::Ja).unwrap()
    });
    let handle = open(cx, InfoKind::Manual);
    let ja = info_window::manual(Lang::Ja, Platform::current());
    let en = info_window::manual(Lang::En, Platform::current());
    assert!(texts(cx, handle).contains(&ja.sections[0]));
    cx.update(|cx| {
        settings::update(cx, |c| c.language = mawok_core::config::Language::En).unwrap()
    });
    cx.run_until_parked();
    let shown = texts(cx, handle);
    assert!(shown.contains(&en.sections[0]));
    assert!(!shown.contains(&ja.sections[0]));
}

// --- 第三者のソフトウェア ---

const LICENSES: &str = r#"{
  "texts": [
    { "id": "MIT", "name": "MIT License", "text": "Copyright (c) brotli authors\n\nPermission is hereby granted" },
    { "id": "BSD-3-Clause", "name": "BSD 3-Clause License", "text": "Redistribution and use" }
  ],
  "packages": [
    { "name": "brotli", "versions": ["8.0.1"], "license": "BSD-3-Clause AND MIT", "repository": "https://github.com/dropbox/rust-brotli", "texts": [1, 0] },
    { "name": "windows_x86_64_msvc", "versions": ["0.52.6", "0.53.0"], "license": "MIT OR Apache-2.0", "repository": null, "texts": [0] }
  ]
}"#;

fn open_licenses(cx: &mut TestAppContext, data: &str) -> AnyWindowHandle {
    let data = data.to_owned();
    cx.update(|cx| cx.set_global(LicenseData(Some(data))));
    open(cx, InfoKind::Licenses)
}

#[gpui_kit::test]
fn パッケージごとに1行で名前_版_ライセンスの式を出し_本文は閉じてある(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("gpui-licenses");
    setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    let shown = texts(cx, handle);
    let lang = cx.update(|cx| settings::lang(cx));
    assert!(shown.contains(&Msg::LicensesTitle.text(lang).to_owned()));
    for text in [
        "brotli",
        "BSD-3-Clause AND MIT",
        "windows_x86_64_msvc",
        "MIT OR Apache-2.0",
    ] {
        assert!(shown.contains(&text.to_owned()), "{text}");
    }
    assert!(!shown.iter().any(|text| text.contains("Redistribution")));
    let toggle = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.find(("license-toggle", 0usize))
    });
    assert_eq!(toggle.expanded(), Some(false));
    assert_eq!(toggle.label(), Some("brotli 8.0.1 BSD-3-Clause AND MIT"));
}

#[gpui_kit::test]
fn 行を開くと条文を見出し付きで全部出し_ソースの置き場所を押すとブラウザーで開く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("gpui-licenses-open");
    let calls = setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    on(cx, handle, |window, cx| {
        window.click(("license-toggle", 0usize), cx)
    });
    let shown = texts(cx, handle);
    for text in [
        "BSD 3-Clause License",
        "Redistribution and use",
        "MIT License",
        "Copyright (c) brotli authors\n\nPermission is hereby granted",
    ] {
        assert!(shown.contains(&text.to_owned()), "{text}");
    }
    on(cx, handle, |window, cx| {
        window.click(("license-source", 0usize), cx)
    });
    assert!(
        calls
            .borrow()
            .effects
            .contains(&"url:https://github.com/dropbox/rust-brotli".to_owned())
    );
    // 置き場所を持たないパッケージは、開いてもリンクを出さない
    on(cx, handle, |window, cx| {
        window.click(("license-toggle", 1usize), cx)
    });
    let has_link = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.try_find(("license-source", 1usize)).is_some()
    });
    assert!(!has_link);
}

#[gpui_kit::test]
fn 一覧を読み込めなければ_その旨だけを出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("gpui-licenses-missing");
    setup(cx, &dir);
    let handle = open_licenses(cx, "");
    let lang = cx.update(|cx| settings::lang(cx));
    assert!(texts(cx, handle).contains(&Msg::LicensesUnavailable.text(lang).to_owned()));
}

#[gpui_kit::test]
fn 第三者のソフトウェアは_esc_と閉じるキーで閉じ_もう一度開くと前面に出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("gpui-licenses-close");
    setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    assert_eq!(open(cx, InfoKind::Licenses), handle);
    on(cx, handle, |window, cx| window.press("escape", cx));
    assert!(window(cx, InfoKind::Licenses).is_none());
    let handle = open_licenses(cx, LICENSES);
    on(cx, handle, |window, cx| window.press(&primary("w"), cx));
    assert!(window(cx, InfoKind::Licenses).is_none());
}

// --- キーボードだけでの操作（Tauri 版のボタン・リンクと同じく、Tab で移れて Enter で押せる） ---

#[gpui_kit::test]
fn 目次はtabで移り_enterでその節へ移る(cx: &mut TestAppContext) {
    let dir = TempDir::new("gpui-manual-keyboard");
    setup(cx, &dir);
    let handle = open(cx, InfoKind::Manual);
    assert!(super::tab_to(cx, handle, ("manual-toc-link", 2usize)));
    on(cx, handle, |window, cx| window.press("enter", cx));
    let item = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.find(("manual-toc-item", 2usize))
    });
    assert_eq!(item.selected(), Some(true));
}

#[gpui_kit::test]
fn ライセンスの行と置き場所はtabで移り_enterで開く(cx: &mut TestAppContext) {
    let dir = TempDir::new("gpui-licenses-keyboard");
    let calls = setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    assert!(super::tab_to(cx, handle, ("license-toggle", 0usize)));
    on(cx, handle, |window, cx| window.press("enter", cx));
    let toggle = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.find(("license-toggle", 0usize))
    });
    assert_eq!(toggle.expanded(), Some(true));
    assert!(super::tab_to(cx, handle, ("license-source", 0usize)));
    on(cx, handle, |window, cx| window.press("enter", cx));
    assert!(
        calls
            .borrow()
            .effects
            .contains(&"url:https://github.com/dropbox/rust-brotli".to_owned())
    );
}
