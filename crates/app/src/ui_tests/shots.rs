//! 画面の状態を PNG に撮る（`just shots`。target/shots）。見た目の直しを、窓を出さずに確かめるため。
//! GPUI の画面の外の描画（Linux は wgpu）で撮り、OS の窓・トレイ・クリップボードは使わない。
//! ADR: Linux でだけ撮る。macOS の描画の層は main のスレッドで作る必要があり（haruka の tests/shots.rs）、
//! Windows には画面の外の描画が無いため。ふだんのテストでは流さない（#[ignore]）。
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use gpui_kit::{
    AnyWindowHandle, AppContext as _, HeadlessAppContext, component::ThemeMode,
    test::TestWindowExt as _,
};
use mawok_core::{
    config::{self, Language},
    test_support::TempDir,
};

use super::{Calls, Fake, paths};
use crate::{
    info_window::LicenseData,
    settings::Settings,
    windows::{self, SettingsCategory},
};

fn output() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/shots");
    std::fs::create_dir_all(&dir).expect("shots directory");
    dir
}

/// 撮る状態ごとに、新しい設定の保存先とアプリを作る
fn app(dir: &TempDir, mode: ThemeMode, language: Language) -> HeadlessAppContext {
    let theme = if mode == ThemeMode::Dark {
        config::Theme::Dark
    } else {
        config::Theme::Light
    };
    let mut settings = Settings::load(&paths(dir));
    settings.config.language = language;
    settings.config.theme = theme;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(crate::assets::AppAssets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.allow_parking();
    let calls = Rc::new(RefCell::new(Calls::default()));
    cx.update(|cx| {
        crate::initialize(cx, settings, Box::new(Fake(calls)), false);
        cx.set_reduce_motion(true);
    });
    cx
}

fn settle(cx: &mut HeadlessAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
}

fn save(cx: &mut HeadlessAppContext, handle: AnyWindowHandle, name: &str) {
    settle(cx, handle);
    let path = output().join(format!("{name}.png"));
    cx.update_window(handle, |_, window, _| window.render_to_image())
        .unwrap()
        .expect("offscreen renderer")
        .save(&path)
        .expect("write PNG");
    println!("{}", path.display());
}

fn settings_window(
    cx: &mut HeadlessAppContext,
    category: Option<SettingsCategory>,
) -> AnyWindowHandle {
    cx.update(|cx| windows::open_settings(cx, category));
    cx.run_until_parked();
    let handle = cx.update(|cx| windows::settings_window(cx).expect("settings window opened"));
    settle(cx, handle);
    handle
}

fn on<R>(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> R,
) -> R {
    let result = cx
        .update_window(handle, |_, window, cx| f(window, cx))
        .unwrap();
    cx.run_until_parked();
    result
}

/// Tab でフォーカスを進め、id の部品に届いたら止まる
fn tab_to(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    id: impl Into<gpui_kit::ElementId>,
) {
    let id = id.into();
    for _ in 0..200 {
        let focused = on(cx, handle, |window, cx| {
            window.render_frame(cx);
            window
                .try_find(id.clone())
                .and_then(|found| found.focused())
        });
        if focused == Some(true) {
            return;
        }
        on(cx, handle, |window, cx| window.press("tab", cx));
    }
    panic!("couldn't reach {id:?} with Tab");
}

const MODES: [(ThemeMode, &str); 2] = [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")];

/// 選択肢の欄だけを出す窓。設定の窓では一般の分類の下のほうにあり、画面の外の描画では窓を広げても並べ直されないため
struct ChoicesOnly;
impl gpui_kit::Render for ChoicesOnly {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        use gpui_kit::{ParentElement as _, Styled as _, component::ActiveTheme as _};
        gpui_kit::div()
            .size_full()
            .p_6()
            .bg(cx.theme().background)
            .child(crate::settings_window::general::choices(
                "theme-choices",
                &[
                    config::Theme::System,
                    config::Theme::Light,
                    config::Theme::Dark,
                ],
                config::Theme::Light,
                |theme| format!("{theme:?}"),
                |_, _, _| {},
            ))
    }
}

#[test]
#[ignore = "just shots で撮る"]
fn 一般の分類と_選択肢のフォーカス() {
    for (mode, theme) in MODES {
        let dir = TempDir::new("mawok-shots-general");
        let mut cx = app(&dir, mode, Language::Ja);
        let handle = settings_window(&mut cx, Some(SettingsCategory::General));
        save(&mut cx, handle, &format!("settings-general-{theme}"));
        let options = gpui_kit::WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds {
                origin: Default::default(),
                size: gpui_kit::size(gpui_kit::px(360.), gpui_kit::px(96.)),
            })),
            focus: true,
            show: false,
            ..Default::default()
        };
        let handle = cx.update(|cx| {
            gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| ChoicesOnly))
                .unwrap()
                .0
        });
        tab_to(&mut cx, handle, ("theme-choices", 1usize));
        save(&mut cx, handle, &format!("settings-choice-focus-{theme}"));
    }
}

#[test]
#[ignore = "just shots で撮る"]
fn 設定のあるフォルダーを選んだときのダイアログ() {
    for (language, name) in [(Language::Ja, "ja"), (Language::En, "en")] {
        let dir = TempDir::new("mawok-shots-folder");
        let mut cx = app(&dir, ThemeMode::Light, language);
        let handle = settings_window(&mut cx, None);
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("settings.toml"), "").unwrap();
        let view = cx
            .update(|cx| cx.global::<windows::Windows>().settings.clone())
            .and_then(|(_, view)| view.upgrade())
            .unwrap();
        on(&mut cx, handle, |window, cx| {
            let pending = crate::settings_window::PendingFolder {
                picked: crate::settings_window::actions::picked_dir(Some(other.clone()), cx),
                bookmark: None,
            };
            view.update(cx, |view, cx| view.ask_folder(pending, window, cx))
        });
        save(&mut cx, handle, &format!("settings-folder-dialog-{name}"));
    }
}

#[test]
#[ignore = "just shots で撮る"]
fn バックアップに戻すダイアログの選択肢のフォーカス() {
    for (mode, theme) in MODES {
        let dir = TempDir::new("mawok-shots-restore");
        let mut cx = app(&dir, mode, Language::Ja);
        cx.update(|cx| crate::settings_window::actions::back_up_now(cx).unwrap());
        cx.update(|cx| {
            cx.global_mut::<Settings>().config.replacements = vec![];
            cx.global_mut::<Settings>().config.text_window_always_on_top ^= true;
            crate::settings_window::actions::back_up_now(cx).unwrap();
        });
        let handle = settings_window(&mut cx, None);
        on(&mut cx, handle, |window, cx| window.click("about", cx));
        on(&mut cx, handle, |window, cx| {
            window.click("backup-restore-open", cx)
        });
        tab_to(&mut cx, handle, ("backup", 1usize));
        save(&mut cx, handle, &format!("settings-restore-focus-{theme}"));
    }
}

#[test]
#[ignore = "just shots で撮る"]
fn 第三者のソフトウェアの行を開いたところ() {
    const LICENSES: &str = r#"{
  "texts": [{ "id": "MIT", "name": "MIT License", "text": "Permission is hereby granted, free of charge." }],
  "packages": [{ "name": "example", "versions": ["1.0.0"], "license": "MIT", "repository": "https://github.com/example/example", "texts": [0] }]
}"#;
    let dir = TempDir::new("mawok-shots-licenses");
    let mut cx = app(&dir, ThemeMode::Light, Language::Ja);
    cx.update(|cx| {
        cx.set_global(LicenseData(Some(LICENSES.into())));
        windows::open_licenses(cx);
    });
    cx.run_until_parked();
    let handle = cx
        .update(|cx| cx.global::<windows::Windows>().licenses.clone())
        .map(|(handle, _)| handle)
        .unwrap();
    on(&mut cx, handle, |window, cx| {
        window.click(("license-toggle", 0usize), cx)
    });
    save(&mut cx, handle, "licenses-open");
}

/// 大きさの見直しの前後を並べて見るため、主な画面（テキストウィンドウと設定の各分類）を撮る
#[test]
#[ignore = "just shots で撮る"]
fn テキストウィンドウと設定の各分類() {
    use crate::draft::DraftState;
    use crate::settings_window::Category;
    use mawok_core::{config::Snippet, text::Replacement};
    for (mode, theme) in MODES {
        let dir = TempDir::new("mawok-shots-screens");
        let mut cx = app(&dir, mode, Language::Ja);
        cx.update(|cx| {
            let config = &mut cx.global_mut::<Settings>().config;
            config.snippets = vec![Snippet {
                name: "挨拶".into(),
                body: "よろしくお願いします".into(),
                enabled: true,
            }];
            config.replacements = vec![Replacement {
                from: "よろ".into(),
                to: "よろしくお願いします".into(),
                enabled: true,
            }];
        });
        // 履歴のボタンを出すため、1件コピーしてから出し直す
        cx.update(crate::draft::show);
        cx.run_until_parked();
        let draft = cx.update(|cx| cx.global::<DraftState>().window.expect("text window"));
        on(&mut cx, draft, |window, cx| {
            window.input("一つ目のテキスト", cx)
        });
        on(&mut cx, draft, |window, cx| {
            window.press(&super::primary("enter"), cx)
        });
        cx.update(crate::draft::show);
        cx.run_until_parked();
        let draft = cx.update(|cx| cx.global::<DraftState>().window.expect("text window"));
        on(&mut cx, draft, |window, cx| {
            window.input("書きかけの文", cx)
        });
        save(&mut cx, draft, &format!("text-window-{theme}"));
        let handle = settings_window(&mut cx, None);
        for category in Category::ALL {
            on(&mut cx, handle, |window, cx| {
                window.click(category.id(), cx)
            });
            save(
                &mut cx,
                handle,
                &format!("settings-{}-{theme}", category.id()),
            );
        }
    }
}

/// 選んだ範囲の地の色を、文字を選べる欄の地ごと（テキストウィンドウ・置き換えのハイライトの上・一覧・設定の欄）に見る
#[test]
#[ignore = "just shots で撮る"]
fn 選んだ文字() {
    use crate::draft::DraftState;
    use gpui_kit::Focusable as _;
    use mawok_core::{config::Snippet, text::Replacement};
    for (mode, theme) in MODES {
        let dir = TempDir::new("mawok-shots-selection");
        let mut cx = app(&dir, mode, Language::Ja);
        cx.update(|cx| {
            let config = &mut cx.global_mut::<Settings>().config;
            config.snippets = vec![Snippet {
                name: "挨拶".into(),
                body: "よろしくお願いします".into(),
                enabled: true,
            }];
            config.replacements = vec![Replacement {
                from: "よろ".into(),
                to: "よろしくお願いします".into(),
                enabled: true,
            }];
        });
        cx.update(crate::draft::show);
        cx.run_until_parked();
        let draft = cx.update(|cx| cx.global::<DraftState>().window.expect("text window"));
        on(&mut cx, draft, |window, cx| {
            window.activate_window();
            window.input("選んだ文字とよろの範囲、選んでいない文字とよろ", cx)
        });
        settle(&mut cx, draft);
        on(&mut cx, draft, |window, cx| {
            for _ in 0..12 {
                window.press("shift-left", cx);
            }
        });
        save(&mut cx, draft, &format!("selection-text-window-{theme}"));
        on(&mut cx, draft, |window, cx| {
            window.click("draft-snippets", cx)
        });
        settle(&mut cx, draft);
        on(&mut cx, draft, |window, cx| {
            window.input("挨拶", cx);
            window.press(&super::primary("a"), cx)
        });
        save(&mut cx, draft, &format!("selection-palette-{theme}"));

        let handle = settings_window(&mut cx, None);
        on(&mut cx, handle, |window, _| window.activate_window());
        let view = cx.update(|cx| windows::settings_view(cx).expect("settings window"));
        for id in ["copy", "draft", "snippets"] {
            on(&mut cx, handle, |window, cx| window.click(id, cx));
            settle(&mut cx, handle);
            if id == "snippets" {
                let key = cx.update(|cx| {
                    *view
                        .read(cx)
                        .snippet_inputs
                        .keys()
                        .next()
                        .expect("snippet row")
                });
                on(&mut cx, handle, |window, cx| {
                    window.click(("snippet-toggle", key), cx)
                });
                settle(&mut cx, handle);
            }
            on(&mut cx, handle, |window, cx| {
                let view = view.read(cx);
                let focus = match id {
                    "copy" => view
                        .replacement_inputs
                        .values()
                        .next()
                        .expect("replacement row")
                        .to
                        .focus_handle(cx),
                    "draft" => view.font_family.focus_handle(cx),
                    _ => view
                        .snippet_inputs
                        .values()
                        .next()
                        .expect("snippet row")
                        .body
                        .focus_handle(cx),
                };
                window.focus(&focus, cx);
                window.press(&super::primary("a"), cx)
            });
            save(&mut cx, handle, &format!("selection-settings-{id}-{theme}"));
        }
    }
}
