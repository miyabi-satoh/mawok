//! ウィンドウを画面なしで開き、OS の副作用を記録する。
use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Decorations, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, Global, Pixels, Point, TestAppContext, VisualTestContext, Window,
    base::test_support::ElementSnapshot,
    px,
    test::{TestInput, TestWindowExt},
};
use mawok_core::{
    config::Config,
    test_support::{TempDir, replacement},
    ui::snippets::new_snippet as snippet,
};

mod a11y;
mod info;
mod layout;
mod settings;
#[cfg(target_os = "linux")]
mod shots;
mod storage;
mod text_window;
mod title_bar;

use crate::{
    draft::{self, DraftState},
    hooks::{DesktopHotkey, OsHooks},
    info_window::InfoKind,
    paths::Paths,
    settings::Settings,
    tray_model::{Entry, Item},
};

// --- テストで共通に使う操作と読み取り ---

/// 窓の中で操作し、それで始まった処理が終わるまで進める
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

/// OS の主な修飾キー（macOS は Cmd、ほかは Ctrl）を付けたキー
fn primary(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    on(cx, handle, |window, cx| window.press(key, cx));
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, id: impl Into<ElementId>) {
    let id = id.into();
    on(cx, handle, |window, cx| window.click(id, cx));
}

/// 開いているメニューの、名前の項目の番号
fn menu_item(window: &mut Window, cx: &mut App, item: &str) -> Option<usize> {
    window.render_frame(cx);
    (0usize..12).find(|ix| {
        window
            .within("popup-menu")
            .try_find(*ix)
            .is_some_and(|snapshot| snapshot.label() == Some(item))
    })
}

/// 開いているメニューの、名前の項目を押す
fn choose_menu_item(cx: &mut TestAppContext, handle: AnyWindowHandle, item: &str) {
    on(cx, handle, |window, cx| {
        let target = menu_item(window, cx, item).unwrap_or_else(|| panic!("menu item {item}"));
        window.within("popup-menu").click(target, cx);
    });
}

/// Tab を押してフォーカスを進め、id の部品に届いたら true を返す。キーボードだけで届くかを見る
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, id: impl Into<ElementId>) -> bool {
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
        press(cx, handle, "tab");
    }
    false
}

/// 描き直してから、部品があるかを見る。変更が描き直しを頼んだかも見るときは、描き直さない `text_window.rs` の `exists` を使う
fn exists(cx: &mut TestAppContext, handle: AnyWindowHandle, id: impl Into<ElementId>) -> bool {
    let id = id.into();
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

/// 描き直してから、部品の状態を読む
fn snapshot(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> ElementSnapshot {
    let id = id.into();
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window.find(id)
    })
}

/// 窓に描いた文字（ラベル・キーキャップ・知らせ）
fn texts(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    on(cx, handle, |window, cx| {
        window.render_frame(cx);
        gpui_kit::base::test_support::texts(window)
            .into_iter()
            .map(|text| text.text().to_owned())
            .collect()
    })
}

fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, (width, height): (f32, f32)) {
    VisualTestContext::from_window(handle, cx)
        .simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
}

/// 窓の装飾をアプリが描く状態にする（GNOME と同じ）。タイトルバーに加えて、窓の内側に枠線を、Linux では影も描く
fn client_decorations(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.simulate_window_decorations_change(
        handle,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
}

/// `client_decorations` の窓で、影が片側に取る幅。デスクトップは窓の大きさを影を除いて決めるので、GPUI の窓はその分だけ大きい
const SHADOW: f32 = if cfg!(target_os = "linux") { 20. } else { 0. };

/// 影と枠線の内側の、アプリの画面を描く範囲
fn frame(window: &Window) -> Bounds<Pixels> {
    let whole = Bounds::new(Point::default(), window.viewport_size());
    match window.window_decorations() {
        Decorations::Server => whole,
        Decorations::Client { .. } => whole.inset(px(SHADOW + 1.)),
    }
}

/// 時計を進め、その間に来た処理が終わるまで進める
fn advance(cx: &mut TestAppContext, duration: Duration) {
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
}

/// 窓からフォーカスを外し、テキストウィンドウを隠すかを決めるまで待つ
fn lose_focus(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    VisualTestContext::from_window(handle, cx).deactivate_window();
    advance(cx, Duration::from_millis(150));
}

/// 窓の全体を塗る色の濃さのうち、いちばん濃いもの。背後がどれだけ隠れるかを表す。
/// 描き直しは頼まず、最後に描いた画面を見る
fn painted_alpha(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    on(cx, handle, |window, _| {
        let size = window.viewport_size();
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|quad| {
                quad.bounds.size.width.0 >= f32::from(size.width) * scale * 0.9
                    && quad.bounds.size.height.0 >= f32::from(size.height) * scale * 0.5
            })
            .filter_map(|quad| quad.background.as_solid())
            .map(|color| color.a)
            .fold(0., f32::max)
    })
}

fn text_window(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.update(|cx| cx.global::<DraftState>().window)
}

/// 入力欄のテキスト
fn text(cx: &mut TestAppContext) -> String {
    cx.update(|cx| text_in(cx))
}

/// 窓の操作の途中で読む、入力欄のテキスト
fn text_in(cx: &App) -> String {
    cx.global::<DraftState>()
        .input
        .as_ref()
        .unwrap()
        .read(cx)
        .value()
        .to_string()
}

/// ホットキーを押す。出すときは、窓ができるまで進める
fn toggle(cx: &mut TestAppContext) {
    cx.update(draft::toggle);
    cx.run_until_parked();
}

/// テキストウィンドウを出す
fn open_text_window(cx: &mut TestAppContext) -> AnyWindowHandle {
    toggle(cx);
    text_window(cx).expect("text window opened")
}

/// `input` に、変換中の文字を入れる。`selection` は、その中で選ぶ範囲
fn compose_into<T: EntityInputHandler>(
    input: &Entity<T>,
    text: &str,
    selection: Range<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let handler = ElementInputHandler::new(window.bounds(), input.clone());
    TestInput::new(handler, window).compose_text(None, text, Some(selection), cx);
}

/// 設定の窓を、開いたときの大きさのまま出す
fn open_settings(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(|cx| crate::windows::open_settings(cx, None));
    cx.run_until_parked();
    cx.update(|cx| crate::windows::settings_window(cx).expect("settings window opened"))
}

fn settings_shown(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| crate::windows::settings_window(cx).is_some())
}

fn lang(cx: &mut TestAppContext) -> mawok_core::i18n::Lang {
    cx.update(|cx| crate::settings::lang(cx))
}

fn config<R>(cx: &mut TestAppContext, read: impl FnOnce(&Config) -> R) -> R {
    cx.update(|cx| read(&cx.global::<Settings>().config))
}

fn configure(cx: &mut TestAppContext, change: impl FnOnce(&mut Config)) {
    cx.update(|cx| crate::settings::update(cx, change).unwrap());
    cx.run_until_parked();
}

fn paths(dir: &TempDir) -> Paths {
    Paths {
        config: dir.join("config"),
        local_data: dir.join("local"),
        logs: dir.join("logs"),
    }
}

/// 設定の保存先のファイルから読み直した設定（保存できたかを見る）
fn saved(dir: &TempDir) -> Config {
    Settings::load(&paths(dir)).config
}

/// トレイのメニューの項目
fn tray_item(cx: &App, id: &str) -> Option<Item> {
    crate::tray::model(cx)
        .entries
        .into_iter()
        .find_map(|entry| match entry {
            Entry::Item(item) if item.id == id => Some(item),
            _ => None,
        })
}

/// 今の設定の保存先
fn directory(cx: &mut TestAppContext) -> std::path::PathBuf {
    cx.update(|cx| cx.global::<Settings>().directory.clone())
}

/// ファイルに保存した履歴
fn saved_history(cx: &mut TestAppContext) -> Vec<String> {
    let path = cx.update(|cx| crate::history_file::path(cx));
    let own = mawok_core::history_store::load(&path).unwrap();
    mawok_core::history_store::merge_others(own, &path).texts()
}

/// テキストウィンドウに出す履歴
fn history(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| cx.global::<DraftState>().history.entries())
}

/// 書いてコピーのキーで隠し、出し直す。履歴に1件足すのに使う
fn copy(cx: &mut TestAppContext, text: &str) -> AnyWindowHandle {
    let handle = text_window(cx).unwrap_or_else(|| open_text_window(cx));
    on(cx, handle, |window, cx| window.input(text, cx));
    press(cx, handle, &primary("enter"));
    open_text_window(cx)
}

/// OS や別の起動から届く要求を送り、終わるまで進める
fn send(cx: &mut TestAppContext, command: crate::Command) {
    let sender = cx.update(|cx| cx.global::<crate::Commands>().0.clone());
    sender.send_blocking(command).unwrap();
    cx.run_until_parked();
}

/// 今のホットキーをほかのアプリが使っていて、起動のときに登録できなかった状態にする
fn fail_hotkey(cx: &mut TestAppContext, calls: &RefCell<Calls>) {
    let current = config(cx, |c| c.hotkey.clone());
    {
        let mut calls = calls.borrow_mut();
        calls.registered.clear();
        calls.taken.insert(current);
    }
    cx.update(crate::hotkey::initialize);
}

/// ホットキーをデスクトップが持っている状態にする
fn desktop_hotkey(calls: &RefCell<Calls>, trigger: &str, keys: Option<&str>, configurable: bool) {
    let mut calls = calls.borrow_mut();
    calls.hotkey_by_desktop = true;
    calls.desktop_hotkey = Some(DesktopHotkey {
        trigger: trigger.into(),
        keys: keys.map(str::to_owned),
        configurable,
    });
}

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
    autostart_reset: bool,
    hotkey_by_desktop: bool,
    /// 窓を最前面に保てない環境（Wayland）か
    never_on_top: bool,
    desktop_hotkey: Option<DesktopHotkey>,
    configure_desktop_hotkey: usize,
    /// 常駐のアプリに戻した後に、利用者がほかのアプリへ移る操作をしたか
    pressed_elsewhere: bool,
}
struct Fake(Rc<RefCell<Calls>>);
impl OsHooks for Fake {
    fn hotkey_by_desktop(&self) -> bool {
        self.0.borrow().hotkey_by_desktop
    }
    fn can_stay_on_top(&self) -> bool {
        !self.0.borrow().never_on_top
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
    fn pressed_elsewhere_since(&self, _at: std::time::Instant) -> bool {
        self.0.borrow().pressed_elsewhere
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
    fn set_autostart(&mut self, enabled: bool) -> Result<(), crate::autostart::AutostartError> {
        self.0
            .borrow_mut()
            .effects
            .push(format!("autostart:{enabled}"));
        self.0.borrow_mut().autostart = enabled;
        Ok(())
    }
    fn autostart_was_reset(&mut self) -> bool {
        self.0.borrow().autostart_reset
    }
    fn autostart_is_current(&mut self) -> bool {
        self.0.borrow().autostart_current
    }
    fn quitting(&mut self) {
        self.0.borrow_mut().effects.push("quit".into());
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
    fail_hotkey(cx, &calls);
    cx.update(|cx| {
        assert!(tray_item(cx, "problem-hotkey").is_some());
        assert!(crate::tray::model(cx).shortcut.is_none());
        crate::hotkey::change(cx, "CommandOrControl+Alt+KeyK").unwrap();
        assert!(tray_item(cx, "problem-hotkey").is_none());
        assert!(crate::tray::model(cx).shortcut.is_some());
    });
}

#[gpui_kit::test]
fn ホットキーの変更を保存できなければ元のキーの登録に戻す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-hotkey-save-failed");
    let calls = setup(cx, &dir);
    let current = config(cx, |c| c.hotkey.clone());
    let new = "CommandOrControl+Alt+KeyK";
    assert_ne!(current, new);
    let result = cx.update(|cx| {
        cx.global_mut::<Settings>().problems.config =
            Some(crate::settings::ConfigProblem::Unavailable(
                mawok_core::settings_files::Unreachable::Missing(dir.join("config")),
            ));
        crate::hotkey::change(cx, new)
    });
    assert_eq!(
        result,
        Err(mawok_core::error_codes::SETTINGS_FOLDER_UNAVAILABLE.into())
    );
    assert_eq!(config(cx, |c| c.hotkey.clone()), current);
    let calls = calls.borrow();
    // 新しいキーをいったん登録してから、元のキーに戻している
    assert!(calls.effects.contains(&format!("register:{new}")));
    assert!(calls.registered.contains(&current));
    assert!(!calls.registered.contains(new));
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
        // 初めての起動では、前に使っていたときの登録を外す
        (false, true, true, Some(false), false),
        // 2回目からは、OS の側で切り替えた分に設定を合わせる
        (false, true, false, None, true),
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
            crate::autostart::settle(cx, first);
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

/// Windows の MSIX 版は、入れ直すと OS の登録が消える
#[gpui_kit::test]
fn 入れ直しで消えたログイン時の起動は_登録し直す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-autostart-reset");
    let calls = setup(cx, &dir);
    for reset in [true, false] {
        {
            let mut calls = calls.borrow_mut();
            calls.effects.clear();
            calls.autostart = false;
            calls.autostart_reset = reset;
        }
        cx.update(|cx| {
            cx.global_mut::<Settings>().config.autostart = true;
            crate::autostart::settle(cx, false);
        });
        assert_eq!(calls.borrow().autostart, reset);
        assert_eq!(config(cx, |c| c.autostart), reset);
    }
}

#[gpui_kit::test]
fn 別の起動からの要求は表示と切り替えを区別する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-second-instance");
    let calls = setup(cx, &dir);
    send(cx, crate::Command::Show);
    let handle = text_window(cx).unwrap();
    on(cx, handle, |window, cx| {
        window.activate_window();
        window.input("text", cx);
    });
    send(cx, crate::Command::Show);
    assert!(text_window(cx).is_some());
    assert!(calls.borrow().copies.is_empty());
    send(cx, crate::Command::Toggle);
    assert!(text_window(cx).is_none());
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
    let opening = cx.update(|cx| {
        use gpui_kit::component::color_picker::{ColorPicker, ColorPickerState};
        struct Picker(Entity<ColorPickerState>);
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
    });
    let (handle, _) = cx.foreground_executor().block_test(opening).unwrap();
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
    fail_hotkey(cx, &calls);
    assert!(cx.update(|cx| cx.global::<Settings>().problems.hotkey));
    let path = dir.join("config/settings.toml");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "[hotkey]\nlinux = \"CommandOrControl+Alt+KeyK\"\nmacos = \"CommandOrControl+Alt+KeyK\"\nwindows = \"CommandOrControl+Alt+KeyK\"\n").unwrap();
    send(cx, crate::Command::SettingsChanged);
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
    toggle(cx);
    let settings_file = dir.join("config/settings.toml");
    std::fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    std::fs::write(&settings_file, "language = \"ja\"\ntheme = \"dark\"\n[hotkey]\nlinux = \"CommandOrControl+Alt+KeyK\"\nmacos = \"CommandOrControl+Alt+KeyK\"\nwindows = \"CommandOrControl+Alt+KeyK\"\n").unwrap();
    send(cx, crate::Command::SettingsChanged);
    cx.update(|cx| {
        assert_eq!(
            cx.global::<Settings>().config.language,
            mawok_core::config::Language::Ja
        );
        assert_eq!(
            gpui_kit::component::Theme::global(cx).mode,
            gpui_kit::component::ThemeMode::Dark
        );
        assert_eq!(
            tray_item(cx, "settings").map(|item| item.label).as_deref(),
            Some("設定…")
        );
        assert_eq!(
            cx.global::<Settings>().config.hotkey,
            "CommandOrControl+Alt+KeyK"
        );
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
        crate::settings::reload(cx);
    });
    cx.run_until_parked();
    assert!(cx.update(|cx| tray_item(cx, "problem-settings").is_some()));
    std::fs::create_dir_all(&chosen).unwrap();
    std::fs::write(chosen.join("settings.toml"), "language = \"ja\"\n").unwrap();
    cx.run_until_parked();
    advance(cx, Duration::from_secs(5));
    cx.update(|cx| {
        assert_eq!(
            cx.global::<Settings>().config.language,
            mawok_core::config::Language::Ja
        );
        assert!(cx.global::<Settings>().problems.config.is_none());
    });
}

#[gpui_kit::test]
fn 起動のときに見失っていた保存先が戻ったら_それまでの履歴を出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-resume-history");
    setup(cx, &dir);
    let chosen = dir.join("missing");
    cx.update(|cx| {
        let state = cx.global_mut::<Settings>();
        state.directory = chosen.clone();
        state.device.settings_dir = Some(chosen.clone());
        crate::settings::reload(cx);
    });
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.global::<Settings>().problems.folder_unavailable()));
    let id = cx.update(|cx| cx.global::<Settings>().device.id.clone());
    let history = mawok_core::history_store::History::default().apply(
        &mawok_core::history_store::HistoryOp::Record {
            text: "前に書いた".into(),
        },
        1,
    );
    std::fs::create_dir_all(&chosen).unwrap();
    mawok_core::history_store::save(&mawok_core::history_store::path_in(&chosen, &id), &history)
        .unwrap();
    cx.run_until_parked();
    advance(cx, Duration::from_secs(5));
    cx.update(|cx| {
        assert!(cx.global::<Settings>().problems.config.is_none());
        assert_eq!(
            cx.global::<DraftState>().history.entries(),
            ["前に書いた".to_string()]
        );
    });
}

#[gpui_kit::test]
fn 今は読み出せない設定のファイルは_読めるまで読み直す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-not-read");
    setup(cx, &dir);
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();
    // macOS 13 の iCloud Drive が、まだ落としていないファイルの代わりに置くもの
    std::fs::write(config.join(".snippets.toml.icloud"), "").unwrap();
    send(cx, crate::Command::SettingsChanged);
    cx.update(|cx| {
        assert_eq!(
            cx.global::<Settings>().problems.config,
            Some(crate::settings::ConfigProblem::NotRead(vec![
                "snippets.toml".into()
            ]))
        );
        assert!(tray_item(cx, "problem-settings-unreadable").is_some());
    });
    std::fs::write(
        config.join("snippets.toml"),
        "[[snippets]]\nname = \"a\"\nbody = \"b\"\n",
    )
    .unwrap();
    std::fs::remove_file(config.join(".snippets.toml.icloud")).unwrap();
    advance(cx, Duration::from_secs(5));
    cx.update(|cx| {
        assert!(cx.global::<Settings>().problems.config.is_none());
        assert_eq!(cx.global::<Settings>().config.snippets.len(), 1);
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
    advance(cx, Duration::from_secs(60 * 60));
    assert_eq!(mawok_core::backup::names(&path).unwrap().len(), 1);
    calls.borrow_mut().now += 23 * 3_600_000;
    advance(cx, Duration::from_secs(60 * 60));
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
    toggle(cx);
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

/// 重ねた後の色の相対輝度（WCAG 2 の式）
fn luminance(color: gpui_kit::Hsla) -> f32 {
    let color = gpui_kit::Rgba::from(color);
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn contrast(a: gpui_kit::Hsla, b: gpui_kit::Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[gpui_kit::test]
fn 選んだ範囲の地の色は_どの入力欄の地とも文字とも見分けられる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-selection-color");
    setup(cx, &dir);
    toggle(cx);
    for dark in [false, true] {
        cx.update(|cx| crate::theme::system_changed(Some(dark), cx));
        cx.update(|cx| {
            let theme = gpui_kit::component::Theme::global(cx);
            assert_eq!(theme.is_dark(), dark);
            // 入力欄は窓の地に、一覧の絞り込みの欄は一覧の地に載る
            for (name, ground) in [
                ("window", theme.background),
                ("input", theme.background.blend(theme.input_background())),
                ("palette", theme.background.blend(theme.popover)),
            ] {
                let selected = ground.blend(theme.selection);
                // 2.5 は macOS のダークの選択の色（#3f638b、2.9）に近い、範囲がひと目で分かる濃さ。
                // 4.5 は WCAG 2 の本文の文字の下限
                let edge = contrast(selected, ground);
                assert!(edge >= 2.5, "{name} dark={dark}: {edge}");
                let text = contrast(selected, theme.foreground);
                assert!(text >= 4.5, "{name} dark={dark}: {text}");
            }
        });
    }
}

#[test]
fn 初回起動と次の起動をデバイス設定で見分ける() {
    let dir = TempDir::new("mawok-first-launch");
    let paths = paths(&dir);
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
    assert_eq!(app.config, loaded.config);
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
            config.replacements = vec![replacement("hello", "world")];
            draft::toggle(cx);
        });
        cx.run_until_parked();
        let handle = text_window(cx).unwrap();
        on(cx, handle, |window, cx| {
            window.input("hello  ", cx);
            window.press(&primary("enter"), cx);
            // 窓が消えるまでの間に描き直されても、案内文が見えない。続けて押したコピーのキーは、2回目のコピーにしない
            assert_eq!(text_in(cx), "hello  ");
            window.press(&primary("enter"), cx);
        });
        assert_eq!(calls.borrow().copies, vec![("world".into(), conceal)]);
        assert_eq!(calls.borrow().returns, 1);
        assert!(text_window(cx).is_none());
        toggle(cx);
        assert_eq!(text(cx), "");
        assert_eq!(
            cx.update(|cx| cx.global::<DraftState>().history.entries().len()),
            1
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
    cx.run_until_parked();
    let handle = text_window(cx).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.input("kept", cx);
        window.press("escape", cx);
    })
    .unwrap();
    calls.borrow_mut().now = 29_999;
    let handle = open_text_window(cx);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(text_in(cx), "kept");
        window.press("escape", cx);
    })
    .unwrap();
    calls.borrow_mut().now = 60_000;
    toggle(cx);
    assert_eq!(text(cx), "");
}

#[gpui_kit::test]
fn 変換中のキーは非表示やコピーに使わない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-composing");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| {
        let input = cx.global::<DraftState>().input.clone().unwrap();
        compose_into(&input, "にほん", 3..3, window, cx);
        assert!(input.read(cx).is_composing());
        window.press(&primary("enter"), cx);
        assert!(cx.global::<DraftState>().window.is_some());
        compose_into(&input, "にほん", 3..3, window, cx);
        window.press("escape", cx);
        assert!(cx.global::<DraftState>().window.is_some());
        window.press("escape", cx);
        assert!(cx.global::<DraftState>().window.is_none());
    });
    assert!(calls.borrow().copies.is_empty());
    assert_eq!(calls.borrow().returns, 1);
}

#[gpui_kit::test]
fn 変換中のホットキーは未確定の文字も含めてコピーする(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-composing-hotkey");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| {
        window.activate_window();
        window.input("abc", cx);
        let input = cx.global::<DraftState>().input.clone().unwrap();
        compose_into(&input, "にほん", 3..3, window, cx);
        assert!(input.read(cx).is_composing());
    });
    toggle(cx);
    assert!(text_window(cx).is_none());
    assert_eq!(calls.borrow().copies[0].0, "abcにほん");
}

#[gpui_kit::test]
fn 閉じるボタンは入力を残して隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-close");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| window.input("kept", cx));
    let mut visual = VisualTestContext::from_window(handle, cx);
    assert!(!visual.simulate_close());
    cx.run_until_parked();
    assert!(text_window(cx).is_none());
    assert_eq!(calls.borrow().returns, 1);
    assert!(calls.borrow().copies.is_empty());
    toggle(cx);
    assert_eq!(text(cx), "kept");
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
        cx.run_until_parked();
        let handle = text_window(cx).unwrap();
        activate(cx, handle);
        let mut visual = VisualTestContext::from_window(handle, cx);
        visual.deactivate_window();
        advance(cx, Duration::from_millis(149));
        assert!(text_window(cx).is_some());
        advance(cx, Duration::from_millis(1));
        assert_eq!(text_window(cx).is_none(), enabled);
        assert_eq!(calls.borrow().returns, 0);
    }
}

/// テキストウィンドウを出したまま、設定を閉じて常駐のアプリに戻した状態にする
fn settled(cx: &mut TestAppContext, dir: &TempDir) -> (Rc<RefCell<Calls>>, AnyWindowHandle) {
    let calls = setup(cx, dir);
    let handle = open_text_window(cx);
    activate(cx, handle);
    cx.update(|cx| {
        cx.set_global(crate::windows::Windows {
            settled_at: Some(std::time::Instant::now()),
            ..Default::default()
        });
    });
    (calls, handle)
}

fn activate(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    on(cx, handle, |window, _| window.activate_window());
}

#[gpui_kit::test]
fn 設定を閉じた操作の通知では隠さず次に外れたら隠す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-blur-after-settling");
    let (calls, handle) = settled(cx, &dir);
    lose_focus(cx, handle);
    assert!(text_window(cx).is_some());
    activate(cx, handle);
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
    assert_eq!(calls.borrow().returns, 0);
}

#[gpui_kit::test]
fn 設定を閉じた操作の通知が続けて2つ届いても隠さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-two-blurs-after-settling");
    let (_calls, handle) = settled(cx, &dir);
    // 1つめの通知の後始末の後、前面に戻る前に2つめを確かめる
    VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.update(draft::schedule_blur);
    advance(cx, Duration::from_millis(150));
    assert!(text_window(cx).is_some());
}

#[gpui_kit::test]
fn 設定を閉じた後に利用者がほかのアプリへ移ったら隠す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-switch-after-settling");
    let (calls, handle) = settled(cx, &dir);
    VisualTestContext::from_window(handle, cx).deactivate_window();
    // 押したことは、フォーカスを失った知らせより後に届くことがある
    calls.borrow_mut().pressed_elsewhere = true;
    advance(cx, Duration::from_millis(150));
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 設定を閉じてから時間がたった通知では隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-late-blur-after-settling");
    let (_calls, handle) = settled(cx, &dir);
    cx.update(|cx| {
        let windows = cx.global_mut::<crate::windows::Windows>();
        windows.settled_at = std::time::Instant::now().checked_sub(crate::windows::SETTLING_LIMIT);
        assert!(windows.settled_at.is_some());
    });
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 設定を閉じた後に使い方を開いたら_使い方の前に出し直さずに隠す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-manual-after-settling");
    let (_calls, handle) = settled(cx, &dir);
    cx.update(crate::windows::open_manual);
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 設定を開いている間はほかのアプリへ移っても隠さない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-blur-while-settings");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    activate(cx, handle);
    open_settings(cx);
    activate(cx, handle);
    lose_focus(cx, handle);
    assert_eq!(text_window(cx), Some(handle));
    // 閉じた後は、また隠す
    cx.update(crate::windows::close_settings);
    cx.run_until_parked();
    activate(cx, handle);
    calls.borrow_mut().pressed_elsewhere = true;
    lose_focus(cx, handle);
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn 設定か使い方を開いている間は最前面に保たない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-topmost-while-settings");
    setup(cx, &dir);
    let stays = |cx: &mut TestAppContext| cx.update(|cx| draft::stays_on_top(cx));
    assert!(stays(cx));
    open_settings(cx);
    assert!(!stays(cx));
    cx.update(crate::windows::close_settings);
    cx.run_until_parked();
    assert!(stays(cx));
    // 作っている間から保たない。使い方が出てからは合わせ直さないため
    cx.update(|cx| {
        crate::windows::open_manual(cx);
        assert!(!draft::stays_on_top(cx));
    });
    cx.run_until_parked();
    assert!(!stays(cx));
    cx.update(|cx| crate::windows::close_info(InfoKind::Manual, cx));
    cx.run_until_parked();
    assert!(stays(cx));
    configure(cx, |c| c.text_window_always_on_top = false);
    assert!(!stays(cx));
}

#[gpui_kit::test]
fn 最初のフォーカスが入る前の通知では隠さない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-before-focus");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    assert!(
        !cx.update_window(handle, |_, window, _| window.is_window_active())
            .unwrap()
    );
    cx.update(draft::schedule_blur);
    cx.run_until_parked();
    advance(cx, Duration::from_millis(150));
    assert!(text_window(cx).is_some());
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
    cx.run_until_parked();
    let handle = text_window(cx).unwrap();
    on(cx, handle, |window, cx| {
        window.activate_window();
        window.input("kept", cx);
    });
    VisualTestContext::from_window(handle, cx).deactivate_window();
    toggle(cx);
    assert!(text_window(cx).is_some());
    assert_eq!(calls.borrow().captures, 2);
    assert!(calls.borrow().copies.is_empty());
    assert_eq!(text(cx), "kept");
}

#[gpui_kit::test]
fn 前面の窓をもう一度呼ぶとコピーして隠す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-active-toggle");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| {
        window.activate_window();
        window.input("hello  ", cx);
    });
    toggle(cx);
    assert!(text_window(cx).is_none());
    assert_eq!(calls.borrow().copies[0].0, "hello");
    assert_eq!(calls.borrow().returns, 1);
}

/// アプリが使う一時フォルダー
#[derive(Default)]
struct UsedDirs(Vec<TempDir>);
impl Global for UsedDirs {}

/// 一時フォルダーを、アプリを手放すまで残す。
/// GPUI は、テストの関数が終わった後に、残っていた処理を実行してからアプリを手放す。関数の終わりにフォルダーを消すと、
/// その処理が履歴のフォルダーやバックアップを書いて、フォルダーを作り直すため
fn keep_until_app_ends(cx: &mut TestAppContext, dir: &TempDir) {
    cx.update(|cx| cx.default_global::<UsedDirs>().0.push(dir.clone()));
}

/// 関数の終わりに処理が残っているテストの、GPUI の後始末と同じ順に進める
#[test]
fn 終わりに処理が残っていても一時フォルダーを残さない() {
    let mut cx = TestAppContext::single();
    let dir = TempDir::new("mawok-temp-dir-removed");
    let path = dir.path().to_owned();
    setup(&mut cx, &dir);
    drop(dir);
    cx.run_until_parked();
    assert!(path.exists());
    cx.update(|cx| cx.quit());
    cx.run_until_parked();
    drop(cx);
    assert!(!path.exists());
}

fn setup(cx: &mut TestAppContext, dir: &TempDir) -> Rc<RefCell<Calls>> {
    keep_until_app_ends(cx, dir);
    let settings = Settings::load(&paths(dir));
    // ログイン時の起動は、設定のとおりに OS に登録してある状態から始める
    let calls = Rc::new(RefCell::new(Calls {
        autostart: settings.config.autostart,
        ..Calls::default()
    }));
    cx.update(|cx| {
        crate::initialize(cx, settings, Box::new(Fake(calls.clone())), false);
    });
    calls
}

#[gpui_kit::test]
fn 起動時は初回だけ窓を表示する(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-launch-ui");
    keep_until_app_ends(cx, &dir);
    let paths = paths(&dir);
    let calls = Rc::new(RefCell::new(Calls::default()));
    let settings = Settings::load(&paths);
    let first = settings.first_launch;
    cx.update(|cx| crate::initialize(cx, settings, Box::new(Fake(calls.clone())), first));
    cx.run_until_parked();
    let handle = text_window(cx).unwrap();
    press(cx, handle, "escape");
    let settings = Settings::load(&paths);
    let first = settings.first_launch;
    cx.update(|cx| crate::initialize(cx, settings, Box::new(Fake(calls.clone())), first));
    cx.run_until_parked();
    assert!(text_window(cx).is_none());
}

#[gpui_kit::test]
fn esc_で隠した入力と取り消しを次の窓に残す(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-escape");
    let calls = setup(cx, &dir);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| {
        window.input("hello", cx);
        window.press("escape", cx);
    });
    assert!(text_window(cx).is_none());
    assert_eq!(calls.borrow().returns, 1);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| {
        assert_eq!(text_in(cx), "hello");
        window.press(&primary("z"), cx);
        assert_eq!(text_in(cx), "");
    });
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

/// GPUI が窓を作るのは次の番なので、作っている途中にもう一度頼まれることがある
#[gpui_kit::test]
fn 作っている途中にもう一度呼んでも窓は1つだけ作る(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-opening-twice");
    let calls = setup(cx, &dir);
    cx.update(|cx| {
        draft::toggle(cx);
        draft::toggle(cx);
        draft::show(cx);
    });
    cx.run_until_parked();
    assert!(text_window(cx).is_some());
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(calls.borrow().captures, 1);
    cx.update(|cx| {
        for _ in 0..2 {
            crate::windows::open_manual(cx);
            crate::windows::open_licenses(cx);
        }
    });
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 3);
    // 閉じた後に、また出せる
    let handle = text_window(cx).unwrap();
    on(cx, handle, |window, cx| window.press("escape", cx));
    assert!(text_window(cx).is_none());
    toggle(cx);
    assert!(text_window(cx).is_some());
}

#[gpui_kit::test]
fn 作っている途中に設定を開いてもどちらも1つずつ出て_閉じるとテキストウィンドウに戻る(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-opening-settings");
    setup(cx, &dir);
    cx.update(|cx| {
        draft::toggle(cx);
        crate::windows::open_settings(cx, None);
        crate::windows::open_settings(cx, None);
    });
    cx.run_until_parked();
    let handle = text_window(cx).unwrap();
    assert_eq!(cx.windows().len(), 2);
    cx.update(crate::windows::close_settings);
    cx.run_until_parked();
    assert_eq!(text_window(cx), Some(handle));
    assert!(on(cx, handle, |window, _| window.is_window_active()));
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn 第三者のソフトウェアの窓を作っている途中に設定を閉じると一緒に消す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-opening-licenses");
    setup(cx, &dir);
    let handle = open_settings(cx);
    cx.update(|cx| {
        crate::windows::open_licenses(cx);
        let _ = handle.update(cx, |_, window, cx| {
            crate::windows::close_settings_requested(window, cx)
        });
    });
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 0);
}
