//! 使い方と第三者のソフトウェアの窓のテスト。
use gpui_kit::{AnyWindowHandle, TestAppContext, point, px, test::TestWindowExt};
use mawok_core::{draft_keys::Platform, i18n::Lang, messages::Msg, test_support::TempDir};

use super::{
    click, configure, exists, lang, on, press, primary, resize, setup, snapshot, tab_to, texts,
};
use crate::{
    info_window::{self, Block, InfoKind, LicenseData, Link},
    settings,
    windows::{self, Windows},
};

pub(super) fn window(cx: &mut TestAppContext, kind: InfoKind) -> Option<AnyWindowHandle> {
    cx.update(|cx| {
        let windows = cx.try_global::<Windows>()?;
        match kind {
            InfoKind::Manual => windows.manual.as_ref().map(|(handle, _)| *handle),
            InfoKind::Licenses => windows.licenses.as_ref().map(|(handle, _)| *handle),
        }
    })
}

pub(super) fn open(cx: &mut TestAppContext, kind: InfoKind) -> AnyWindowHandle {
    cx.update(|cx| match kind {
        InfoKind::Manual => windows::open_manual(cx),
        InfoKind::Licenses => windows::open_licenses(cx),
    });
    cx.run_until_parked();
    window(cx, kind).expect("window opened")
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
    let dir = TempDir::new("mawok-manual");
    setup(cx, &dir);
    let handle = open(cx, InfoKind::Manual);
    let lang = lang(cx);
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
        snapshot(cx, handle, ("manual-section", last))
            .bounds()
            .origin
            .y
    };
    let before = top(cx);
    click(cx, handle, ("manual-toc-item", last));
    // 本文も、押した節まで動く
    assert!(top(cx) < before);
    let selected = snapshot(cx, handle, ("manual-toc-item", last)).selected();
    assert_eq!(selected, Some(true));
    // もう一度開いても2つ目は出さない
    assert_eq!(open(cx, InfoKind::Manual), handle);
    press(cx, handle, "escape");
    assert!(window(cx, InfoKind::Manual).is_none());
}

#[gpui_kit::test]
fn 開いたまま表示言語を変えると_本文と目次がその言語に替わる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-manual-language");
    setup(cx, &dir);
    cx.update(|cx| {
        settings::update(cx, |c| c.language = mawok_core::config::Language::Ja).unwrap()
    });
    let handle = open(cx, InfoKind::Manual);
    let ja = info_window::manual(Lang::Ja, Platform::current());
    let en = info_window::manual(Lang::En, Platform::current());
    assert!(texts(cx, handle).contains(&ja.sections[0]));
    configure(cx, |c| c.language = mawok_core::config::Language::En);
    let shown = texts(cx, handle);
    assert!(shown.contains(&en.sections[0]));
    assert!(!shown.contains(&ja.sections[0]));
}

// --- 第三者のソフトウェア ---

pub(super) const LICENSES: &str = r#"{
  "texts": [
    { "id": "MIT", "name": "MIT License", "text": "Copyright (c) brotli authors\n\nPermission is hereby granted" },
    { "id": "BSD-3-Clause", "name": "BSD 3-Clause License", "text": "Redistribution and use" }
  ],
  "packages": [
    { "name": "brotli", "versions": ["8.0.1"], "license": "BSD-3-Clause AND MIT", "repository": "https://github.com/dropbox/rust-brotli", "texts": [1, 0] },
    { "name": "windows_x86_64_msvc", "versions": ["0.52.6", "0.53.0"], "license": "MIT OR Apache-2.0", "repository": null, "texts": [0] }
  ]
}"#;

pub(super) fn open_licenses(cx: &mut TestAppContext, data: &str) -> AnyWindowHandle {
    let data = data.to_owned();
    cx.update(|cx| cx.set_global(LicenseData(Some(data))));
    open(cx, InfoKind::Licenses)
}

#[gpui_kit::test]
fn パッケージごとに1行で名前_版_ライセンスの式を出し_本文は閉じてある(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-licenses");
    setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    let shown = texts(cx, handle);
    let lang = lang(cx);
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
    let toggle = snapshot(cx, handle, ("license-toggle", 0usize));
    assert_eq!(toggle.expanded(), Some(false));
    assert_eq!(toggle.label(), Some("brotli 8.0.1 BSD-3-Clause AND MIT"));
}

#[gpui_kit::test]
fn 行を開くと条文を見出し付きで全部出し_ソースの置き場所を押すとブラウザーで開く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-licenses-open");
    let calls = setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    click(cx, handle, ("license-toggle", 0usize));
    let shown = texts(cx, handle);
    for text in [
        "BSD 3-Clause License",
        "Redistribution and use",
        "MIT License",
        "Copyright (c) brotli authors\n\nPermission is hereby granted",
    ] {
        assert!(shown.contains(&text.to_owned()), "{text}");
    }
    click(cx, handle, ("license-source", 0usize));
    assert!(
        calls
            .borrow()
            .effects
            .contains(&"url:https://github.com/dropbox/rust-brotli".to_owned())
    );
    // 置き場所を持たないパッケージは、開いてもリンクを出さない
    click(cx, handle, ("license-toggle", 1usize));
    assert!(!exists(cx, handle, ("license-source", 1usize)));
}

#[gpui_kit::test]
fn 一覧を読み込めなければ_その旨だけを出す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-licenses-missing");
    setup(cx, &dir);
    let handle = open_licenses(cx, "");
    let lang = lang(cx);
    assert!(texts(cx, handle).contains(&Msg::LicensesUnavailable.text(lang).to_owned()));
}

#[gpui_kit::test]
fn 第三者のソフトウェアは_esc_と閉じるキーで閉じ_もう一度開くと前面に出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-licenses-close");
    setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    assert_eq!(open(cx, InfoKind::Licenses), handle);
    press(cx, handle, "escape");
    assert!(window(cx, InfoKind::Licenses).is_none());
    let handle = open_licenses(cx, LICENSES);
    press(cx, handle, &primary("w"));
    assert!(window(cx, InfoKind::Licenses).is_none());
}

// --- キーボードだけでの操作 ---

#[gpui_kit::test]
fn 目次はtabで移り_enterでその節へ移る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-manual-keyboard");
    setup(cx, &dir);
    let handle = open(cx, InfoKind::Manual);
    assert!(tab_to(cx, handle, ("manual-toc-link", 2usize)));
    press(cx, handle, "enter");
    let item = snapshot(cx, handle, ("manual-toc-item", 2usize));
    assert_eq!(item.selected(), Some(true));
}

#[gpui_kit::test]
fn ライセンスの行と置き場所はtabで移り_enterで開く(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-licenses-keyboard");
    let calls = setup(cx, &dir);
    let handle = open_licenses(cx, LICENSES);
    assert!(tab_to(cx, handle, ("license-toggle", 0usize)));
    press(cx, handle, "enter");
    let toggle = snapshot(cx, handle, ("license-toggle", 0usize));
    assert_eq!(toggle.expanded(), Some(true));
    assert!(tab_to(cx, handle, ("license-source", 0usize)));
    press(cx, handle, "enter");
    assert!(
        calls
            .borrow()
            .effects
            .contains(&"url:https://github.com/dropbox/rust-brotli".to_owned())
    );
}

#[gpui_kit::test]
fn 本文は上下とページのキーで送れる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-manual-scroll-keys");
    setup(cx, &dir);
    let handle = open(cx, InfoKind::Manual);
    let mut top = |key: &str| {
        press(cx, handle, key);
        f32::from(
            snapshot(cx, handle, ("manual-section", 0usize))
                .bounds()
                .top(),
        )
    };
    let start = top("home");
    let line = top("down");
    assert!(line < start);
    let page = top("pagedown");
    assert!(page < line - (start - line));
    let end = top("end");
    assert!(end < page);
    // 端では動かない
    assert_eq!(top("pagedown"), end);
    assert!(top("up") > end);
    assert_eq!(top("home"), start);
}

/// 文の端から端までをマウスで選び、コピーのキーを押す
fn copy_text(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) -> Option<String> {
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        let bounds = gpui_kit::base::test_support::texts(window)
            .into_iter()
            .find(|shown| shown.text() == text)
            .unwrap_or_else(|| panic!("{text}"))
            .bounds();
        window.drag(
            bounds.origin + point(px(1.), px(2.)),
            bounds.bottom_right() - point(px(1.), px(2.)),
            cx,
        );
        window.press(&primary("c"), cx);
    });
    cx.read_from_clipboard().and_then(|item| item.text())
}

#[gpui_kit::test]
fn 条文と使い方の文を選んでコピーできる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-info-copy");
    setup(cx, &dir);
    let licenses = open_licenses(cx, LICENSES);
    click(cx, licenses, ("license-toggle", 0usize));
    for license in [
        "Redistribution and use",
        "Copyright (c) brotli authors\n\nPermission is hereby granted",
    ] {
        assert_eq!(copy_text(cx, licenses, license).as_deref(), Some(license));
    }
    // 使い方の最初の段落
    let manual = open(cx, InfoKind::Manual);
    let paragraph = info_window::manual(lang(cx), Platform::current())
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Paragraph(runs) => Some(info_window::plain(runs)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        copy_text(cx, manual, &paragraph).as_deref(),
        Some(paragraph.as_str())
    );
}

/// 使い方の本文の文字に重ねたリンクを押せる
#[gpui_kit::test]
fn 本文のリンクを押すと_その節へ移る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-manual-link");
    setup(cx, &dir);
    configure(cx, |c| c.language = mawok_core::config::Language::Ja);
    let handle = open(cx, InfoKind::Manual);
    resize(cx, handle, (900., 1400.));
    let manual = info_window::manual(Lang::Ja, Platform::current());
    let section = manual
        .sections
        .iter()
        .position(|title| title == "設定")
        .unwrap();
    // リンクのある文を、見える所に出す
    let from = manual
        .sections
        .iter()
        .position(|title| title == "設定の保存先を変える")
        .unwrap();
    click(cx, handle, ("manual-toc-item", from));
    let bounds = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        gpui_kit::base::test_support::texts(window)
            .into_iter()
            .find(|shown| shown.text().contains("「設定」を参照"))
            .expect("paragraph with a link")
            .bounds()
    });
    // リンクの位置は組み方で変わるので、文の中を順に押して探す
    let moved = |cx: &mut TestAppContext| {
        snapshot(cx, handle, ("manual-toc-item", section)).selected() == Some(true)
    };
    assert!(!moved(cx));
    let mut y = bounds.top() + px(6.);
    'search: while y < bounds.bottom() {
        let mut x = bounds.left() + px(4.);
        while x < bounds.right() {
            on(cx, handle, |window, cx| {
                window.drag(point(x, y), point(x, y), cx)
            });
            if moved(cx) {
                break 'search;
            }
            x += px(8.);
        }
        y += px(12.);
    }
    assert!(moved(cx));
}
