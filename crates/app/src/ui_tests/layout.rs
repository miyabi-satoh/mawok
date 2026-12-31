//! 画面の操作できる部品（ボタン・入力欄・切り替えなど）の矩形から、重なり・ウィンドウからのはみ出し・潰れを止める。
//! 文言の長さ・言語・文字の大きさ・ウィンドウの大きさで崩れる所は、部品ごとの表示のテストでは気づけないため。
//! 見るのは、テスト用に登録された部品（`elements()` が返すもの）だけ。文字の切れと見た目の釣り合いは、撮った画面（shots.rs）を目で見る
use gpui_kit::{
    AppContext as _, Role, TestAppContext,
    test::{TestQueryExt, TestWindowExt},
};
use mawok_core::{messages::Msg, test_support::TempDir};

use super::{
    SHADOW, click, client_decorations, configure, exists, frame, info, lang, on, open_settings,
    open_text_window, press, primary, replacement, resize, setup, snapshot, snippet, tab_to,
    text_window, texts,
};
use crate::{
    draft::{self, DraftState},
    info_window::InfoKind,
    settings_window::actions::back_up_now,
    windows,
};

#[derive(Clone, Debug)]
struct Part {
    path: Vec<gpui_kit::ElementId>,
    label: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    text: bool,
}

fn problems(parts: &[Part], width: f32, height: f32) -> Vec<String> {
    let mut result = Vec::new();
    for (i, a) in parts.iter().enumerate() {
        // 縦にスクロールする区画の中の部品は、上下にはみ出していてもスクロールで届くので、左右だけを見る
        let scrolls = ["content-scroll", "manual-toc", "licenses-scroll"]
            .iter()
            .any(|id| a.path.contains(&(*id).into()));
        if a.x < -1.
            || a.x + a.width > width + 1.
            || (!scrolls && (a.y < -1. || a.y + a.height > height + 1.))
        {
            result.push(format!("cut-off: {} {a:?}", a.label));
        }
        if a.width < 15. || a.height < 15. || (a.text && a.width < 95.) {
            result.push(format!("squashed: {} {a:?}", a.label));
        }
        for b in &parts[i + 1..] {
            // 親子は重なって当然なので除く。同じ path の2つ（同じ ID で並べた部品）は見る
            if a.path.len() != b.path.len()
                && (a.path.starts_with(&b.path) || b.path.starts_with(&a.path))
            {
                continue;
            }
            // ADR: 一覧はテキストウィンドウの上に重ねて出す。
            let palette = |p: &Part| p.path.contains(&"palette".into());
            if palette(a) != palette(b) {
                continue;
            }
            let overlap_x = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
            let overlap_y = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
            if overlap_x > 1. && overlap_y > 1. {
                result.push(format!("overlap: {a:?} / {b:?}"));
            }
        }
    }
    result
}

/// 一覧の行。押して選ぶ部品だが role を持たないので、ID で数える
fn row(path: &[gpui_kit::ElementId]) -> bool {
    matches!(path.last(), Some(gpui_kit::ElementId::NamedInteger(name, _)) if name.as_ref() == "palette-row")
}

fn interactive(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::DefaultButton
            | Role::Link
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::ComboBox
            | Role::EditableComboBox
            | Role::ListBoxOption
            | Role::MenuItem
            | Role::Tab
            | Role::Slider
            | Role::SpinButton
    )
}

/// その状態に届いていることの確認に使う、状態ごとの見込み
#[derive(Clone, Copy, Default)]
struct Expect {
    /// 変えた後のウィンドウの大きさ
    size: (f32, f32),
    /// テキストウィンドウのボタンが出ているか（テキストウィンドウでなければ None）
    buttons: Option<bool>,
    /// 一覧を開いているか
    palette: bool,
    /// 出ているはずの部品の ID。その画面の内容が描かれていなければ、枠だけを見ていることになる
    needs: &'static [&'static str],
}

/// path に、その名前の ID（連番つきも）があるか
fn named(path: &[gpui_kit::ElementId], id: &str) -> bool {
    path.iter().any(|part| match part {
        gpui_kit::ElementId::Name(name) | gpui_kit::ElementId::NamedInteger(name, _) => {
            name.as_ref() == id
        }
        _ => false,
    })
}

fn collect(
    cx: &mut TestAppContext,
    handle: gpui_kit::AnyWindowHandle,
    state: &str,
    expect: Expect,
) -> Vec<String> {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
    cx.update_window(handle, |_, window, _| {
        let size = window.viewport_size();
        let elements = window.elements();
        // スクロールして見えていない部品も、その画面が描かれた目印になる
        for id in expect.needs {
            assert!(
                elements.iter().any(|e| named(e.path(), id)),
                "{state}: {id} が出ていない"
            );
        }
        let parts: Vec<_> = elements
            .into_iter()
            .filter(|e| e.visible() && (e.role().is_some_and(interactive) || row(e.path())))
            .map(|e| {
                let bounds = e.bounds();
                Part {
                    path: e.path().to_vec(),
                    label: e.label().unwrap_or("").into(),
                    x: bounds.origin.x.into(),
                    y: bounds.origin.y.into(),
                    width: bounds.size.width.into(),
                    height: bounds.size.height.into(),
                    // 幅の下限を当てない欄: 数だけを書く欄（中身が数。役割は文字の入力欄で返る）と、決まった7文字（#RRGGBB）を書く色の欄
                    text: !e.value().is_some_and(|v| v.parse::<u32>().is_ok())
                        && !e.path().contains(&"text-color".into())
                        && matches!(
                            e.role(),
                            Some(
                                Role::TextInput
                                    | Role::MultilineTextInput
                                    | Role::SearchInput
                                    | Role::PasswordInput
                            )
                        ),
                }
            })
            .collect();
        assert!(
            !parts.is_empty(),
            "{state}: 操作できる部品が1つも描かれていない"
        );
        // 大きさを変えたつもりで既定のまま見ていないこと
        assert_eq!(
            (f32::from(size.width), f32::from(size.height)),
            expect.size,
            "{state}: ウィンドウの大きさが変わっていない"
        );
        // ボタンを出す状態は、ボタンが出ていなければ入力欄を見ているだけになる
        if let Some(shown) = expect.buttons {
            for id in ["draft-copy", "draft-menu", "draft-pin"] {
                assert_eq!(
                    parts.iter().any(|p| p.path.contains(&id.into())),
                    shown,
                    "{state}: {id} の表示が見込みと違う"
                );
            }
        }
        // 一覧を開いた状態は、行が出ていなければ下の画面を見ているだけになる
        if expect.palette {
            let rows = parts.iter().filter(|p| row(&p.path)).count();
            assert!(rows >= 3, "{state}: 一覧の行が出ていない（{rows} 行）");
        }
        problems(&parts, size.width.into(), size.height.into())
            .into_iter()
            .map(|p| format!("{state}: {p}"))
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn 画面の部品の矩形(cx: &mut TestAppContext) {
    use crate::{settings::Settings, settings_window::Category};
    use mawok_core::config::{Language, MAX_DRAFT_FONT_SIZE, MIN_DRAFT_FONT_SIZE, Snippet};
    let dir = TempDir::new("mawok-layout");
    setup(cx, &dir);
    let mut found = Vec::new();
    for language in [Language::Ja, Language::En] {
        for font in [MIN_DRAFT_FONT_SIZE, MAX_DRAFT_FONT_SIZE] {
            cx.update(|cx| {
                let config = &mut cx.global_mut::<Settings>().config;
                config.language = language;
                config.text_font_size = font;
                config.show_text_window_buttons = true;
                // 行どうしも比べられるよう、一覧の行を押し広げる長い名前を3つずつ入れる
                config.snippets = (1..=3)
                    .map(|n| Snippet {
                        name: format!("{n} A long snippet name that does not fit in one row of the list / 一覧の一行に収まらない長い定型文の名前"),
                        body: "text".into(),
                        enabled: true,
                    })
                    .collect();
                for n in 1..=3 {
                    cx.global_mut::<DraftState>().history.record(&format!(
                        "{n} {}",
                        "A long history entry that does not fit in one row / 一行に収まらない長い履歴 ".repeat(4)
                    ));
                }
                draft::toggle(cx);
            });
            cx.run_until_parked();
            let handle = text_window(cx).unwrap();
            for (size_name, size) in [
                ("default", draft::DRAFT_SIZE),
                ("minimum", draft::DRAFT_MIN_SIZE),
            ] {
                resize(cx, handle, size);
                let condition = format!("{language:?} {size_name} font={font}");
                cx.update(|cx| {
                    crate::settings::update(cx, |c| c.show_text_window_buttons = false).unwrap()
                });
                found.extend(collect(
                    cx,
                    handle,
                    &format!("text empty {condition}"),
                    Expect {
                        size,
                        buttons: Some(false),
                        ..Default::default()
                    },
                ));
                cx.update(|cx| {
                    crate::settings::update(cx, |c| c.show_text_window_buttons = true).unwrap()
                });
                found.extend(collect(
                    cx,
                    handle,
                    &format!("text buttons {condition}"),
                    Expect {
                        size,
                        buttons: Some(true),
                        ..Default::default()
                    },
                ));
                on(cx, handle, |window, cx| window.input("example", cx));
                found.extend(collect(
                    cx,
                    handle,
                    &format!("text filled {condition}"),
                    Expect {
                        size,
                        buttons: Some(true),
                        ..Default::default()
                    },
                ));
                for (name, key) in [("history", "r"), ("snippets", "k")] {
                    press(cx, handle, &primary(key));
                    found.extend(collect(
                        cx,
                        handle,
                        &format!("text {name} {condition}"),
                        Expect {
                            size,
                            palette: true,
                            ..Default::default()
                        },
                    ));
                    press(cx, handle, "escape");
                }
                press(cx, handle, &primary("a"));
                press(cx, handle, "backspace");
            }
            press(cx, handle, "escape");
        }
        let handle = open_settings(cx);
        for (size_name, size) in [
            ("default", windows::SETTINGS_SIZE),
            ("minimum", windows::SETTINGS_MIN_SIZE),
        ] {
            resize(cx, handle, size);
            for category in Category::ALL {
                // 押した分類に替わっていなければ、同じページを見直しているだけになる
                let selected = on(cx, handle, |window, cx| {
                    window.click(category.id(), cx);
                    window.render_frame(cx);
                    window
                        .find(format!("category-{}", category.id()))
                        .selected()
                });
                assert_eq!(
                    selected,
                    Some(true),
                    "settings {category:?}: 分類が替わっていない"
                );
                found.extend(collect(
                    cx,
                    handle,
                    &format!("settings {category:?} {language:?} {size_name}"),
                    Expect {
                        size,
                        // その分類にだけある部品
                        needs: match category {
                            Category::General => &["autostart"],
                            Category::Keys => &["hotkey-button"],
                            Category::Text => &["text-color"],
                            Category::Copy => &["replacements-add"],
                            Category::Snippets => &["snippets-add"],
                            Category::About => &["terms"],
                        },
                        ..Default::default()
                    },
                ));
            }
        }
        press(cx, handle, "escape");
        for manual in [true, false] {
            let (handle, default) = if manual {
                (info::open(cx, InfoKind::Manual), windows::MANUAL_SIZE)
            } else {
                // 埋め込みの一覧は `just licenses` を実行した手元にしか無いので、テストのデータで開く
                (
                    info::open_licenses(cx, info::LICENSES),
                    windows::LICENSES_SIZE,
                )
            };
            for (size_name, size) in [("default", default), ("minimum", windows::INFO_MIN_SIZE)] {
                resize(cx, handle, size);
                found.extend(collect(
                    cx,
                    handle,
                    &format!("info manual={manual} {language:?} {size_name}"),
                    Expect {
                        size,
                        needs: if manual {
                            &["manual-toc-link"]
                        } else {
                            &["license-toggle"]
                        },
                        ..Default::default()
                    },
                ));
                if !manual {
                    // 行を開くと、出どころのリンクとライセンスの本文が出る
                    click(cx, handle, ("license-toggle", 0usize));
                    found.extend(collect(
                        cx,
                        handle,
                        &format!("info licenses expanded {language:?} {size_name}"),
                        Expect {
                            size,
                            needs: &["license-toggle", "license-source"],
                            ..Default::default()
                        },
                    ));
                    click(cx, handle, ("license-toggle", 0usize));
                }
            }
            press(cx, handle, "escape");
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// 装飾をデスクトップが描く窓と、アプリが描く窓（GNOME）の両方にして、見える大きさが同じ窓で見る
fn with_both_decorations(
    cx: &mut TestAppContext,
    handle: gpui_kit::AnyWindowHandle,
    mut check: impl FnMut(&mut TestAppContext, &str, f32),
) {
    check(cx, "desktop frame", 0.);
    client_decorations(cx, handle);
    check(cx, "app frame", SHADOW * 2.);
}

#[gpui_kit::test]
fn 項目の多い一覧は下の列に重ならない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-layout-palette");
    setup(cx, &dir);
    configure(cx, |c| {
        c.show_text_window_buttons = true;
        c.snippets = (0..40).map(|n| snippet(&format!("{n}"), "text")).collect();
    });
    let handle = open_text_window(cx);
    let mut found = Vec::new();
    with_both_decorations(cx, handle, |cx, name, shadow| {
        for (width, height) in [draft::DRAFT_SIZE, draft::DRAFT_MIN_SIZE] {
            resize(cx, handle, (width + shadow, height + shadow));
            press(cx, handle, &primary("k"));
            let list = snapshot(cx, handle, "palette").bounds();
            let bottom_row = snapshot(cx, handle, "draft-copy").bounds();
            if list.bottom() > bottom_row.top() {
                found.push(format!(
                    "{name} {width}x{height}: {list:?} / {bottom_row:?}"
                ));
            }
            press(cx, handle, "escape");
            assert!(!exists(cx, handle, "palette"));
        }
    });
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[gpui_kit::test]
fn 文字が大きく窓が小さくても_案内は下の列に重ならない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-layout-guidance");
    setup(cx, &dir);
    configure(cx, |c| {
        c.show_text_window_buttons = true;
        c.text_font_size = mawok_core::config::MAX_DRAFT_FONT_SIZE;
    });
    let handle = open_text_window(cx);
    resize(cx, handle, draft::DRAFT_MIN_SIZE);
    let guidance = snapshot(cx, handle, "draft-guidance").bounds();
    let bottom_row = snapshot(cx, handle, "draft-copy").bounds();
    assert!(
        guidance.bottom() <= bottom_row.top(),
        "{guidance:?} / {bottom_row:?}"
    );
}

#[gpui_kit::test]
fn バックアップの一覧が長くても_ボタンまで窓に収まる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-layout-backups");
    let calls = setup(cx, &dir);
    for n in 0..12u64 {
        calls.borrow_mut().now = 1_800_000_000_000 + n * 60_000;
        configure(cx, |c| {
            c.replacements = vec![replacement(&format!("{n}"), "x")]
        });
        cx.update(|cx| back_up_now(cx).unwrap());
    }
    let handle = open_settings(cx);
    click(cx, handle, "about");
    let mut found = Vec::new();
    with_both_decorations(cx, handle, |cx, name, shadow| {
        for (width, height) in [windows::SETTINGS_SIZE, windows::SETTINGS_MIN_SIZE] {
            // 開くボタンは最小の大きさではスクロールしないと押せないので、既定の大きさで開いてから変える
            let (open_width, open_height) = windows::SETTINGS_SIZE;
            resize(cx, handle, (open_width + shadow, open_height + shadow));
            click(cx, handle, "backup-restore-open");
            resize(cx, handle, (width + shadow, height + shadow));
            // 戻すと、一覧の上に知らせが出て、一覧はその分だけ低くなる
            for notice in [false, true] {
                if notice {
                    // 今と同じ設定のバックアップは選べないので、選べるもののうち先頭を選ぶ
                    let index = (0..12usize)
                        .find(|n| snapshot(cx, handle, ("backup", *n)).disabled() != Some(true))
                        .unwrap();
                    assert!(tab_to(cx, handle, ("backup", index)));
                    press(cx, handle, "space");
                    click(cx, handle, "backup-restore");
                    let restored = Msg::BackupRestored.text(lang(cx)).to_owned();
                    assert!(texts(cx, handle).contains(&restored));
                }
                let list = snapshot(cx, handle, "backups").bounds();
                let button = snapshot(cx, handle, "backup-restore").bounds();
                let frame = on(cx, handle, |window, _| frame(window));
                if list.top() < frame.top()
                    || list.bottom() > button.top()
                    || button.bottom() > frame.bottom()
                {
                    found.push(format!(
                        "{name} {width}x{height} notice={notice}: {list:?} / {button:?} / {frame:?}"
                    ));
                }
            }
            press(cx, handle, "escape");
            assert!(!exists(cx, handle, "backups"));
        }
    });
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn 矩形の重なりとはみ出しと潰れを検出する() {
    let part = |id: &'static str, x, y, width, height| Part {
        path: vec![id.into()],
        label: id.into(),
        x,
        y,
        width,
        height,
        text: false,
    };
    let a = part("a", 0., 0., 20., 20.);
    assert!(
        problems(&[a.clone(), part("b", 10., 10., 20., 20.)], 100., 100.)
            .iter()
            .any(|p| p.starts_with("overlap"))
    );
    assert!(
        problems(&[part("b", 90., 0., 20., 20.)], 100., 100.)
            .iter()
            .any(|p| p.starts_with("cut-off"))
    );
    assert!(
        problems(&[part("b", 0., 0., 10., 20.)], 100., 100.)
            .iter()
            .any(|p| p.starts_with("squashed"))
    );
    let mut narrow = part("text", 0., 0., 94., 20.);
    narrow.text = true;
    assert!(
        problems(&[narrow], 100., 100.)
            .iter()
            .any(|p| p.starts_with("squashed"))
    );
    let mut child = a.clone();
    child.path.push("child".into());
    assert!(problems(&[a.clone(), child], 100., 100.).is_empty());
    // 同じ ID で並べた部品どうしは、親子でないので見る
    assert!(
        problems(&[a.clone(), part("a", 10., 10., 20., 20.)], 100., 100.)
            .iter()
            .any(|p| p.starts_with("overlap"))
    );
    assert!(problems(&[a, part("b", 19., 0., 20., 20.)], 100., 100.).is_empty());
}
