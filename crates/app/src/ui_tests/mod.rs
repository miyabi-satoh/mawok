//! ウィンドウを画面なしで開き、OS の副作用を記録する。
use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AppContext, ElementInputHandler, TestAppContext, VisualTestContext,
    test::{TestInput, TestWindowExt},
};
use mawok_core::test_support::TempDir;

/// Tab を押してフォーカスを進め、id の部品に届いたら true を返す。キーボードだけで届くかを見る
pub(super) fn tab_to(
    cx: &mut TestAppContext,
    handle: gpui_kit::AnyWindowHandle,
    id: impl Into<gpui_kit::ElementId>,
) -> bool {
    let id = id.into();
    for _ in 0..200 {
        let focused = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window
                    .try_find(id.clone())
                    .and_then(|found| found.focused())
            })
            .unwrap();
        if focused == Some(true) {
            return true;
        }
        cx.update_window(handle, |_, window, cx| window.press("tab", cx))
            .unwrap();
        cx.run_until_parked();
    }
    false
}

mod a11y;
mod info;
mod layout;
mod settings;
#[cfg(target_os = "linux")]
mod shots;
mod text_window;
mod title_bar;

use crate::{
    draft::{self, DraftState},
    hooks::{DesktopHotkey, OsHooks},
    paths::Paths,
    settings::Settings,
};

#[derive(Default)]
struct Calls {
    copies: Vec<(String, bool)>,
    /// 入っていれば、コピーをこのエラーで失敗させる
    copy_error: Option<String>,
    captures: usize,
    returns: usize,
    now: u64,
    effects: Vec<String>,
    registered: std::collections::BTreeSet<String>,
    taken: std::collections::BTreeSet<String>,
    autostart: bool,
    autostart_current: bool,
    hotkey_by_desktop: bool,
    desktop_hotkey: Option<DesktopHotkey>,
    configure_desktop_hotkey: usize,
}
struct Fake(Rc<RefCell<Calls>>);
impl OsHooks for Fake {
    fn hotkey_by_desktop(&self) -> bool {
        self.0.borrow().hotkey_by_desktop
    }
    fn desktop_hotkey(&self) -> Option<DesktopHotkey> {
        self.0.borrow().desktop_hotkey.clone()
    }
    fn configure_desktop_hotkey(&mut self) {
        self.0.borrow_mut().configure_desktop_hotkey += 1;
    }
    fn use_native_window(&self) -> bool {
        false
    }
    fn copy(&mut self, text: &str, conceal: bool) -> Result<(), String> {
        if let Some(error) = self.0.borrow().copy_error.clone() {
            return Err(error);
        }
        self.0.borrow_mut().copies.push((text.into(), conceal));
        Ok(())
    }
    fn capture_return_target(&mut self) {
        self.0.borrow_mut().captures += 1;
    }
    fn return_focus(&mut self) -> Box<dyn FnOnce()> {
        let calls = self.0.clone();
        Box::new(move || calls.borrow_mut().returns += 1)
    }
    fn now_ms(&self) -> u64 {
        self.0.borrow().now
    }
    fn register_hotkey(&mut self, key: &str) -> Result<(), String> {
        let mut calls = self.0.borrow_mut();
        calls.effects.push(format!("register:{key}"));
        if calls.taken.contains(key) {
            return Err("taken".into());
        }
        calls.registered.insert(key.into());
        Ok(())
    }
    fn unregister_hotkey(&mut self, key: &str) -> Result<(), String> {
        let mut calls = self.0.borrow_mut();
        calls.effects.push(format!("unregister:{key}"));
        calls.registered.remove(key);
        Ok(())
    }
    fn hotkey_registered(&self, key: &str) -> bool {
        self.0.borrow().registered.contains(key)
    }
    fn autostart(&mut self) -> Result<bool, String> {
        self.0.borrow_mut().effects.push("autostart".into());
        Ok(self.0.borrow().autostart)
    }
    fn set_autostart(&mut self, enabled: bool) -> Result<(), String> {
        self.0
            .borrow_mut()
            .effects
            .push(format!("autostart:{enabled}"));
        Ok(())
    }
    fn autostart_is_current(&mut self) -> bool {
        self.0.borrow().autostart_current
    }
    fn update_tray(&mut self) {
        self.0.borrow_mut().effects.push("tray".into());
    }
    fn set_component_language(&mut self, lang: mawok_core::i18n::Lang) {
        self.0
            .borrow_mut()
            .effects
            .push(format!("language:{lang:?}"));
    }
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        self.0.borrow_mut().effects.push(format!("url:{url}"));
        Ok(())
    }
    fn reveal(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.0
            .borrow_mut()
            .effects
            .push(format!("reveal:{}", path.display()));
        Ok(())
    }
}

#[gpui_kit::test]
fn ホットキーが登録できないとトレイに知らせ変更後に消える(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-hotkey-error");
    let calls = setup(cx, &dir);
    let original = cx.update(|cx| cx.global::<Settings>().config.hotkey.clone());
    {
        let mut calls = calls.borrow_mut();
        calls.registered.clear();
        calls.taken.insert(original);
    }
    cx.update(crate::hotkey::initialize);
    cx.update(|cx| {
        let menu = crate::tray::model(cx);
        assert!(menu.entries.iter().any(
            |e| matches!(e, crate::tray_model::Entry::Item(item) if item.id == "problem-hotkey")
        ));
        assert!(menu.shortcut.is_none());
        crate::hotkey::change(cx, "CommandOrControl+Alt+KeyK").unwrap();
        let menu = crate::tray::model(cx);
        assert!(!menu.entries.iter().any(
            |e| matches!(e, crate::tray_model::Entry::Item(item) if item.id == "problem-hotkey")
        ));
        assert!(menu.shortcut.is_some());
    });
}

#[gpui_kit::test]
fn ログイン時の起動は初回と以後でosの状態に合わせる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-autostart");
    let calls = setup(cx, &dir);
    for (configured, registered, first, expected_write, expected_setting) in [
        (true, false, true, Some(true), true),
        (true, false, false, None, false),
        (false, true, false, Some(false), false),
        (true, true, false, Some(true), true),
    ] {
        {
            let mut calls = calls.borrow_mut();
            calls.effects.clear();
            calls.autostart = registered;
            calls.autostart_current = false;
        }
        cx.update(|cx| {
            cx.global_mut::<Settings>().config.autostart = configured;
            crate::autostart::settle_with_hooks(cx, first);
        });
        let writes: Vec<_> = calls
            .borrow()
            .effects
            .iter()
            .filter(|s| s.starts_with("autostart:"))
            .cloned()
            .collect();
        assert_eq!(
            writes,
            expected_write
                .map(|v| vec![format!("autostart:{v}")])
                .unwrap_or_default()
        );
        assert_eq!(
            cx.update(|cx| cx.global::<Settings>().config.autostart),
            expected_setting
        );
    }
}

#[gpui_kit::test]
fn 別の起動からの要求は表示と切り替えを区別する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-second-instance");
    let calls = setup(cx, &dir);
    let sender = cx.update(|cx| cx.global::<crate::Commands>().0.clone());
    sender.send_blocking(crate::Command::Show).unwrap();
    cx.run_until_parked();
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.input("text", cx);
    })
    .unwrap();
    cx.run_until_parked();
    sender.send_blocking(crate::Command::Show).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
    assert!(calls.borrow().copies.is_empty());
    sender.send_blocking(crate::Command::Toggle).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
    assert_eq!(calls.borrow().copies[0].0, "text");
}

#[gpui_kit::test]
fn 部品の言語を起動したときと表示言語を変えたときに合わせる(
    cx: &mut TestAppContext,
) {
    use mawok_core::config::Language;
    let dir = TempDir::new("mawok-component-language");
    let calls = setup(cx, &dir);
    let languages = || -> Vec<String> {
        let mut calls = calls.borrow_mut();
        let effects = std::mem::take(&mut calls.effects);
        effects
            .into_iter()
            .filter(|effect| effect.starts_with("language:"))
            .collect()
    };
    let shown = cx.update(|cx| crate::settings::lang(cx));
    assert_eq!(languages(), [format!("language:{shown:?}")]);
    for (language, expected) in [(Language::Ja, "Ja"), (Language::En, "En")] {
        // 画面で変えたときも、ほかのデバイスで変えたファイルを読み直したときも、同じ所を通る
        cx.update(|cx| crate::settings::update(cx, |c| c.language = language).unwrap());
        assert_eq!(languages(), [format!("language:{expected}")]);
    }
    cx.update(|cx| crate::settings::update(cx, |c| c.text_font_size = 20).unwrap());
    assert!(languages().is_empty());
}

/// 部品の言語を本当に変えるのは、このテストだけにする（プロセスに1つなので、ほかのテストと変え合う）
#[gpui_kit::test]
fn 部品の文言が表示言語で出る(cx: &mut TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;
    use mawok_core::i18n::Lang;
    let dir = TempDir::new("mawok-component-texts");
    setup(cx, &dir);
    let handle = cx
        .update(|cx| {
            use gpui_kit::component::color_picker::{ColorPicker, ColorPickerState};
            struct Picker(gpui_kit::Entity<ColorPickerState>);
            impl gpui_kit::Render for Picker {
                fn render(
                    &mut self,
                    _: &mut gpui_kit::Window,
                    _: &mut gpui_kit::Context<Self>,
                ) -> impl gpui_kit::IntoElement {
                    ColorPicker::new(&self.0)
                }
            }
            gpui_kit::open_window(Default::default(), cx, |window, cx| {
                let state = cx.new(|cx| ColorPickerState::new(window, cx));
                state.update(cx, |state, cx| state.set_open(true, cx));
                cx.new(|_| Picker(state))
            })
        })
        .unwrap()
        .0;
    for (lang, expected) in [(Lang::Ja, "パレット"), (Lang::En, "Palette")] {
        crate::hooks::set_component_language(lang);
        cx.run_until_parked();
        let labels: Vec<_> = cx
            .update_window(handle, |_, window, cx| {
                window.refresh();
                window.render_frame(cx);
                window
                    .elements()
                    .iter()
                    .filter_map(|element| element.label().map(str::to_owned))
                    .collect()
            })
            .unwrap();
        assert!(labels.iter().any(|label| label == expected), "{labels:?}");
    }
}

#[gpui_kit::test]
fn トレイの画像を読み込める(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-tray-icon");
    setup(cx, &dir);
    let (pixels, width, height) = cx.update(|cx| crate::tray::icon(cx).unwrap());
    assert_eq!(pixels.len(), width as usize * height as usize * 4);
    assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
}

#[gpui_kit::test]
fn ファイルで別のキーに変えると登録失敗の知らせが消える(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-reload-hotkey-error");
    let calls = setup(cx, &dir);
    let old = cx.update(|cx| cx.global::<Settings>().config.hotkey.clone());
    {
        let mut calls = calls.borrow_mut();
        calls.registered.clear();
        calls.taken.insert(old);
    }
    cx.update(crate::hotkey::initialize);
    assert!(cx.update(|cx| cx.global::<Settings>().problems.hotkey));
    let path = dir.join("config/settings.toml");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "[hotkey]\nlinux = \"CommandOrControl+Alt+KeyK\"\nmacos = \"CommandOrControl+Alt+KeyK\"\nwindows = \"CommandOrControl+Alt+KeyK\"\n").unwrap();
    let sender = cx.update(|cx| cx.global::<crate::Commands>().0.clone());
    sender
        .send_blocking(crate::Command::SettingsChanged)
        .unwrap();
    cx.run_until_parked();
    assert!(!cx.update(|cx| cx.global::<Settings>().problems.hotkey));
    assert!(
        calls
            .borrow()
            .registered
            .contains("CommandOrControl+Alt+KeyK")
    );
}

#[gpui_kit::test]
fn 外部の設定変更を画面とトレイとホットキーへ反映する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-reload");
    let calls = setup(cx, &dir);
    cx.update(crate::draft::toggle);
    let settings_file = dir.join("config/settings.toml");
    std::fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    std::fs::write(&settings_file, "language = \"ja\"\ntheme = \"dark\"\n[hotkey]\nlinux = \"CommandOrControl+Alt+KeyK\"\nmacos = \"CommandOrControl+Alt+KeyK\"\nwindows = \"CommandOrControl+Alt+KeyK\"\n").unwrap();
    let sender = cx.update(|cx| cx.global::<crate::Commands>().0.clone());
    sender
        .send_blocking(crate::Command::SettingsChanged)
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(cx.global::<Settings>().config.language, mawok_core::config::Language::Ja);
        assert_eq!(gpui_kit::component::Theme::global(cx).mode, gpui_kit::component::ThemeMode::Dark);
        assert!(crate::tray::model(cx).entries.iter().any(|entry| matches!(entry, crate::tray_model::Entry::Item(item) if item.id == "settings" && item.label == "設定…")));
        assert_eq!(cx.global::<Settings>().config.hotkey, "CommandOrControl+Alt+KeyK");
    });
    assert!(
        calls
            .borrow()
            .registered
            .contains("CommandOrControl+Alt+KeyK")
    );
}

#[gpui_kit::test]
fn 保存先が戻ったら読み直し問題を消す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-resume");
    setup(cx, &dir);
    let chosen = dir.join("missing");
    cx.update(|cx| {
        let state = cx.global_mut::<Settings>();
        state.directory = chosen.clone();
        state.device.settings_dir = Some(chosen.clone());
        assert!(!crate::settings::check_folder(cx));
        assert!(crate::tray::model(cx).entries.iter().any(|entry| matches!(entry, crate::tray_model::Entry::Item(item) if item.id == "problem-settings")));
    });
    std::fs::create_dir_all(&chosen).unwrap();
    std::fs::write(chosen.join("settings.toml"), "language = \"ja\"\n").unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            cx.global::<Settings>().config.language,
            mawok_core::config::Language::Ja
        );
        assert!(cx.global::<Settings>().problems.config.is_none());
    });
}

#[gpui_kit::test]
fn バックアップは一日経ってから変更を残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-daily-backup");
    let calls = setup(cx, &dir);
    calls.borrow_mut().now = 1_700_000_000_000;
    cx.run_until_parked();
    let path = dir.join("local/backups");
    assert_eq!(mawok_core::backup::names(&path).unwrap().len(), 1);
    cx.update(|cx| cx.global_mut::<Settings>().config.language = mawok_core::config::Language::Ja);
    calls.borrow_mut().now += 3_600_000;
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(60 * 60));
    cx.run_until_parked();
    assert_eq!(mawok_core::backup::names(&path).unwrap().len(), 1);
    calls.borrow_mut().now += 23 * 3_600_000;
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(60 * 60));
    cx.run_until_parked();
    cx.update(crate::backup::run_if_due);
    let names = mawok_core::backup::names(&path).unwrap();
    assert_eq!(names.len(), 2);
    assert_eq!(
        mawok_core::backup::read(&path, &names[0]).unwrap(),
        mawok_core::config::stored_entries(&cx.update(|cx| cx.global::<Settings>().config.clone()))
    );
}

#[gpui_kit::test]
fn システムの明暗が変わると窓の配色も変わる(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-system-theme");
    setup(cx, &dir);
    cx.update(crate::draft::toggle);
    cx.update(|cx| crate::theme::system_changed(Some(true), cx));
    assert_eq!(
        cx.update(|cx| gpui_kit::component::Theme::global(cx).mode),
        gpui_kit::component::ThemeMode::Dark
    );
    assert_eq!(
        cx.update(|cx| gpui_kit::component::Theme::global(cx).colors.background),
        gpui_kit::rgb(0x0a0a0a).into()
    );
    cx.update(|cx| crate::theme::system_changed(Some(false), cx));
    assert_eq!(
        cx.update(|cx| gpui_kit::component::Theme::global(cx).mode),
        gpui_kit::component::ThemeMode::Light
    );
    assert_eq!(
        cx.update(|cx| gpui_kit::component::Theme::global(cx).colors.background),
        gpui_kit::rgb(0xffffff).into()
    );
}

#[test]
fn 初回起動と次の起動をデバイス設定で見分ける() {
    let dir = TempDir::new("mawok-first-launch");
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
    let paths = Paths {
        config: root.join("settings"),
        local_data: root.join("local"),
        logs: root.join("local/logs"),
    };
    let app = Settings::load(&paths);
    let os = mawok_core::config::choice_name(&mawok_core::draft_keys::Platform::current());
    let loaded = mawok_core::settings_files::load_config(
        &root.join("settings"),
        &os,
        &device,
        &Default::default(),
    );
    assert!(loaded.unreadable.is_empty());
    assert_eq!(app.config, loaded.config);
    assert_eq!(
        loaded.config.hotkey,
        match mawok_core::draft_keys::Platform::current() {
            mawok_core::draft_keys::Platform::MacOs => "Alt+Space",
            mawok_core::draft_keys::Platform::Windows => "CommandOrControl+Alt+KeyM",
            mawok_core::draft_keys::Platform::Linux => "Super+KeyM",
        }
    );
    assert_eq!(loaded.config.language, mawok_core::config::Language::Ja);
    assert_eq!(loaded.config.theme, mawok_core::config::Theme::Dark);
    assert_eq!(loaded.config.replacements[0].to, "よろしくお願いします");
}

#[gpui_kit::test]
fn コピーのキーは整えた内容と履歴の印を渡す(cx: &mut TestAppContext) {
    for conceal in [false, true] {
        let dir = TempDir::new("mawok-copy");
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
        cx.run_until_parked();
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
    let dir = TempDir::new("mawok-clear-after");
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

#[gpui_kit::test]
fn 変換中のキーは非表示やコピーに使わない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-composing");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        let handler = ElementInputHandler::new(window.bounds(), input.clone());
        TestInput::new(handler, window).compose_text(None, "にほん", Some(3..3), cx);
        assert!(input.read(cx).is_composing());
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            cx,
        );
        assert!(cx.global::<DraftState>().window.is_some());
        let handler = ElementInputHandler::new(window.bounds(), input.clone());
        TestInput::new(handler, window).compose_text(None, "にほん", Some(3..3), cx);
        window.press("escape", cx);
        assert!(cx.global::<DraftState>().window.is_some());
        window.press("escape", cx);
        assert!(cx.global::<DraftState>().window.is_none());
    })
    .unwrap();
    assert!(calls.borrow().copies.is_empty());
    cx.run_until_parked();
    assert_eq!(calls.borrow().returns, 1);
}

#[gpui_kit::test]
fn 変換中のホットキーは未確定の文字も含めてコピーする(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-composing-hotkey");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.input("abc", cx);
        let input = cx.global::<DraftState>().input.clone().unwrap();
        let handler = ElementInputHandler::new(window.bounds(), input.clone());
        TestInput::new(handler, window).compose_text(None, "にほん", Some(3..3), cx);
        assert!(input.read(cx).is_composing());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(draft::toggle);
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
    assert_eq!(calls.borrow().copies[0].0, "abcにほん");
}

#[gpui_kit::test]
fn 閉じるボタンは入力を残して隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-close");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| window.input("kept", cx))
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle, cx);
    assert!(!visual.simulate_close());
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
    assert_eq!(calls.borrow().returns, 1);
    assert!(calls.borrow().copies.is_empty());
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
        "kept"
    );
}

#[gpui_kit::test]
fn フォーカスを離れたとき設定に応じて150ミリ秒後に隠す(
    cx: &mut TestAppContext,
) {
    for enabled in [true, false] {
        let dir = TempDir::new("mawok-blur");
        let calls = setup(cx, &dir);
        cx.update(|cx| {
            cx.global_mut::<Settings>().config.hide_text_window_on_blur = enabled;
            draft::toggle(cx);
        });
        let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
        cx.update_window(handle, |_, window, _| window.activate_window())
            .unwrap();
        cx.run_until_parked();
        let mut visual = VisualTestContext::from_window(handle, cx);
        visual.deactivate_window();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(149));
        cx.run_until_parked();
        assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| cx.global::<DraftState>().window.is_none()),
            enabled
        );
        assert_eq!(calls.borrow().returns, 0);
    }
}

#[gpui_kit::test]
fn 設定を閉じた直後の通知では隠さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-blur-after-settling");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        cx.set_global(crate::windows::Windows {
            settled_at: Some(std::time::Instant::now()),
            ..Default::default()
        });
    });
    VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(150));
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
    assert_eq!(calls.borrow().returns, 0);
}

#[gpui_kit::test]
fn 最初のフォーカスが入る前の通知では隠さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-before-focus");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    assert!(
        !cx.update_window(handle, |_, window, _| window.is_window_active())
            .unwrap()
    );
    cx.update(draft::schedule_blur);
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(150));
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
    assert_eq!(calls.borrow().returns, 0);
}

#[gpui_kit::test]
fn 前面にない窓を呼ぶとコピーせず戻り先を取り直す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-inactive-toggle");
    let calls = setup(cx, &dir);
    cx.update(|cx| {
        cx.global_mut::<Settings>().config.hide_text_window_on_blur = false;
        draft::toggle(cx);
    });
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.input("kept", cx);
    })
    .unwrap();
    cx.run_until_parked();
    VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.update(draft::toggle);
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_some()));
    assert_eq!(calls.borrow().captures, 2);
    assert!(calls.borrow().copies.is_empty());
    assert_eq!(
        cx.update(|cx| cx
            .global::<DraftState>()
            .input
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .to_string()),
        "kept"
    );
}

#[gpui_kit::test]
fn 前面の窓をもう一度呼ぶとコピーして隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-active-toggle");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.input("hello  ", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(draft::toggle);
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
    assert_eq!(calls.borrow().copies[0].0, "hello");
    assert_eq!(calls.borrow().returns, 1);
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
        crate::initialize(cx, settings, Box::new(Fake(calls.clone())), false);
    });
    calls
}

#[gpui_kit::test]
fn 起動時は初回だけ窓を表示する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-launch-ui");
    let paths = Paths {
        config: dir.join("config"),
        local_data: dir.join("local"),
        logs: dir.join("logs"),
    };
    let calls = Rc::new(RefCell::new(Calls::default()));
    let settings = Settings::load(&paths);
    let first = settings.first_launch;
    cx.update(|cx| crate::initialize(cx, settings, Box::new(Fake(calls.clone())), first));
    cx.run_until_parked();
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| window.press("escape", cx))
        .unwrap();
    cx.run_until_parked();
    let settings = Settings::load(&paths);
    let first = settings.first_launch;
    cx.update(|cx| crate::initialize(cx, settings, Box::new(Fake(calls.clone())), first));
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<DraftState>().window.is_none()));
}

#[gpui_kit::test]
fn esc_で隠した入力と取り消しを次の窓に残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-escape");
    let calls = setup(cx, &dir);
    cx.update(draft::toggle);
    let handle = cx.update(|cx| cx.global::<DraftState>().window.unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.input("hello", cx);
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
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

/// Windows では、作り直すと開いているメニューが消える
#[gpui_kit::test]
fn トレイに出す内容が変わらない設定の変更では_メニューを作り直さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-tray-unchanged");
    let calls = setup(cx, &dir);
    let updates = |cx: &mut TestAppContext, change: fn(&mut mawok_core::config::Config)| {
        calls.borrow_mut().effects.clear();
        cx.update(|cx| crate::settings::update(cx, change).unwrap());
        let effects = &calls.borrow().effects;
        effects.iter().filter(|effect| *effect == "tray").count()
    };
    // OS の表示言語に左右されないよう、日本語から始める
    updates(cx, |config| {
        config.language = mawok_core::config::Language::Ja
    });
    assert_eq!(updates(cx, |config| config.text_history_size = 5), 0);
    assert_eq!(
        updates(cx, |config| config.language =
            mawok_core::config::Language::En),
        1
    );
    assert_eq!(updates(cx, |config| config.text_history_size = 6), 0);
}
