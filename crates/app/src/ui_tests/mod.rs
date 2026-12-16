use std::{cell::RefCell, rc::Rc};

use gpui_kit::{AppContext, TestAppContext, test::TestWindowExt};
use mawok_core::test_support::TempDir;

use crate::{
    draft::{self, DraftState},
    hooks::{Hooks, OsHooks},
    paths::Paths,
    settings::Settings,
};

#[derive(Default)]
struct Calls {
    copies: Vec<(String, bool)>,
    captures: usize,
    returns: usize,
    now: u64,
}
struct Fake(Rc<RefCell<Calls>>);
impl OsHooks for Fake {
    fn copy(&mut self, text: &str, conceal: bool) -> Result<(), String> {
        self.0.borrow_mut().copies.push((text.into(), conceal));
        Ok(())
    }
    fn capture_return_target(&mut self) {
        self.0.borrow_mut().captures += 1;
    }
    fn return_focus(&mut self) {
        self.0.borrow_mut().returns += 1;
    }
    fn now_ms(&self) -> u64 {
        self.0.borrow().now
    }
}

#[test]
fn 初回起動と次の起動をデバイス設定で見分ける() {
    let dir = TempDir::new("gpui-first-launch");
    let paths = Paths {
        config: dir.join("config"),
        local_data: dir.join("local"),
        logs: dir.join("logs"),
    };
    assert!(Settings::load(&paths).first_launch);
    assert!(!Settings::load(&paths).first_launch);
}

#[test]
fn tauri_の設定フォルダーを読む() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/fixtures/tauri-settings");
    let device = mawok_core::device::load(&root.join("local/device.json")).unwrap();
    let loaded = mawok_core::settings_files::load_config(
        &root.join("settings"),
        "linux",
        &device,
        &Default::default(),
    );
    assert!(loaded.unreadable.is_empty());
    assert_eq!(loaded.config.hotkey, "Super+KeyM");
    assert_eq!(loaded.config.language, mawok_core::config::Language::Ja);
    assert_eq!(loaded.config.theme, mawok_core::config::Theme::Dark);
    assert_eq!(loaded.config.replacements[0].to, "よろしくお願いします");
}

#[gpui_kit::test]
fn コピーのキーは整えた内容と履歴の印を渡す(cx: &mut TestAppContext) {
    for conceal in [false, true] {
        let dir = TempDir::new("gpui-copy");
        let calls = setup(cx, &dir);
        cx.update(|cx| {
            let config = &mut cx.global_mut::<Settings>().config;
            config.trim_trailing_whitespace = true;
            config.exclude_from_clipboard_history = conceal;
            config.replacements = vec![mawok_core::text::Replacement {
                from: "hello".into(),
                to: "world".into(),
                enabled: true,
            }];
            draft::toggle(cx);
        });
        let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
        cx.update_window(handle, |_, window, cx| {
            window.input("hello  ", cx);
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-enter"
                } else {
                    "ctrl-enter"
                },
                cx,
            );
        })
        .unwrap();
        assert_eq!(calls.borrow().copies, vec![("world".into(), conceal)]);
        assert_eq!(calls.borrow().returns, 1);
        assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
        assert_eq!(
            cx.update(|cx| cx
                .global::<DraftState>()
                .input
                .as_ref()
                .unwrap()
                .read(cx)
                .value()
                .to_string()),
            ""
        );
    }
}

#[gpui_kit::test]
fn 非表示の時間が設定を超えたときだけ入力を消す(cx: &mut TestAppContext) {
    let dir = TempDir::new("gpui-clear-after");
    let calls = setup(cx, &dir);
    cx.update(|cx| {
        cx.global_mut::<Settings>().config.clear_text_after =
            mawok_core::config::ClearTextAfter::Seconds30;
        draft::toggle(cx);
    });
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.input("kept", cx);
        window.press("escape", cx);
    })
    .unwrap();
    calls.borrow_mut().now = 29_999;
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(
            cx.global::<DraftState>()
                .input
                .as_ref()
                .unwrap()
                .read(cx)
                .value()
                .as_ref(),
            "kept"
        );
        window.press("escape", cx);
    })
    .unwrap();
    calls.borrow_mut().now = 60_000;
    cx.update(draft::toggle);
    assert_eq!(
        cx.update(|cx| cx
            .global::<DraftState>()
            .input
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .to_string()),
        ""
    );
}

fn setup(cx: &mut TestAppContext, dir: &TempDir) -> Rc<RefCell<Calls>> {
    let calls = Rc::new(RefCell::new(Calls::default()));
    let paths = Paths {
        config: dir.join("config"),
        local_data: dir.join("local"),
        logs: dir.join("logs"),
    };
    let settings = Settings::load(&paths);
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_global(settings);
        cx.set_global(DraftState::default());
        cx.set_global(Hooks(Box::new(Fake(calls.clone()))));
    });
    calls
}

#[gpui_kit::test]
fn esc_で隠した入力と取り消しを次の窓に残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("gpui-escape");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.input("hello", cx);
        window.press("escape", cx);
    })
    .unwrap();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
    assert_eq!(calls.borrow().returns, 1);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(
            cx.global::<DraftState>()
                .input
                .as_ref()
                .unwrap()
                .read(cx)
                .value()
                .as_ref(),
            "hello"
        );
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
            cx,
        );
        assert_eq!(
            cx.global::<DraftState>()
                .input
                .as_ref()
                .unwrap()
                .read(cx)
                .value()
                .as_ref(),
            ""
        );
    })
    .unwrap();
}
