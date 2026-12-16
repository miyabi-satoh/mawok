//! フェーズ 0 の試作: ホットキーで出す GPUI の複数行の入力欄で、日本語の IME と窓の動きを確かめる。
//!
//! 窓の種類（`--kind normal|popup`）と出し入れの仕方（`--hide close|os`）を切り替えて比べる。
//! 起きたことはすべて、時刻（起動からのミリ秒）を付けて標準エラーと `--log` のファイルに出す。
//! 確かめ方は README.md。

mod log;
mod plat;

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use gpui_kit::{
    base::async_util,
    component::input::{InputEvent, Textarea, TextareaState},
    *,
};

use crate::log::log;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Normal,
    PopUp,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HideMode {
    /// 窓を閉じて、次に出すときに作り直す（haruka の macOS・Linux の形）
    Close,
    /// 窓を閉じずに OS の呼び出しで隠す（macOS は orderOut、Windows は ShowWindow）。Linux には無いので Close になる
    Os,
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub kind: Kind,
    pub hide: HideMode,
    pub hotkey: String,
    pub topmost: bool,
    pub hide_on_blur: bool,
    pub show_at_start: bool,
    /// macOS: GPUI より先に NSApplication を作る（gpui#134 の回避策。NonactivatingPanel で IME が効かない）
    pub early_nsapp: bool,
    pub log_path: Option<String>,
}

impl Opts {
    fn parse(args: &[String]) -> Self {
        let mut opts = Opts {
            kind: Kind::Normal,
            hide: if cfg!(windows) {
                HideMode::Os
            } else {
                HideMode::Close
            },
            hotkey: "CmdOrCtrl+Shift+Space".into(),
            topmost: true,
            hide_on_blur: true,
            show_at_start: false,
            early_nsapp: false,
            log_path: None,
        };
        let mut it = args.iter().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--kind" => {
                    opts.kind = match it.next().map(String::as_str) {
                        Some("popup") => Kind::PopUp,
                        _ => Kind::Normal,
                    }
                }
                "--hide" => {
                    opts.hide = match it.next().map(String::as_str) {
                        Some("os") => HideMode::Os,
                        _ => HideMode::Close,
                    }
                }
                "--hotkey" => opts.hotkey = it.next().cloned().unwrap_or_default(),
                "--no-topmost" => opts.topmost = false,
                "--no-hide-on-blur" => opts.hide_on_blur = false,
                "--show" => opts.show_at_start = true,
                "--early-nsapp" => opts.early_nsapp = true,
                "--log" => opts.log_path = it.next().cloned(),
                _ => {}
            }
        }
        if cfg!(target_os = "linux") && opts.hide == HideMode::Os {
            opts.hide = HideMode::Close;
        }
        opts
    }
}

/// GPUI のスレッドへ渡す知らせ
pub enum Msg {
    /// ホットキーか `--toggle`。`at` は受けた時刻（出るまでの速さを測る起点）
    Toggle {
        at: Instant,
        source: &'static str,
        token: Option<String>,
    },
    Stats,
    Quit,
}

/// 描いた回数。何もしていないときに描き続けていないかを見る
pub static RENDERS: AtomicU64 = AtomicU64::new(0);

/// アプリの間ずっと生きる状態（窓より長い）
struct Shell {
    opts: Opts,
    window: Option<AnyWindowHandle>,
    native: Option<plat::Native>,
    view: Option<Entity<Draft>>,
    /// Os の出し入れで、隠している間
    hidden: bool,
    /// Close で閉じたときに残した書きかけ
    kept_text: String,
    return_target: plat::ReturnTarget,
    /// 出してから一度でもフォーカスが入ったか（入っていなければ、外れても隠さない）
    focused_once: bool,
    _hotkeys: Option<GlobalHotKeyManager>,
}

impl Global for Shell {}

struct Draft {
    input: Entity<TextareaState>,
    pending_show: Option<Instant>,
    _subs: Vec<Subscription>,
}

impl Draft {
    fn new(text: &str, shown_at: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx));
        if !text.is_empty() {
            input.update(cx, |state, cx| {
                state.set_value(text.to_string(), window, cx)
            });
        }
        let mut subs = Vec::new();
        subs.push(cx.subscribe(&input, |_, input, event: &InputEvent, cx| {
            let state = input.read(cx);
            match event {
                InputEvent::Change => log!(
                    "input change: value={:?} composing={}",
                    state.value(),
                    state.is_composing()
                ),
                InputEvent::PressEnter { secondary, shift } => log!(
                    "input PressEnter secondary={secondary} shift={shift} composing={}",
                    state.is_composing()
                ),
                InputEvent::Focus => log!("input focus"),
                InputEvent::Blur => log!("input blur"),
            }
        }));
        subs.push(cx.observe_window_activation(window, |_, window, cx| {
            let active = window.is_window_active();
            log!("window active={active} frontmost={}", plat::frontmost_app());
            if active {
                cx.global_mut::<Shell>().focused_once = true;
            } else {
                schedule_blur_hide(cx);
            }
        }));
        let focus = input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        Self {
            input,
            pending_show: Some(shown_at),
            _subs: subs,
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let composing = self.input.read(cx).is_composing();
        let ks = &event.keystroke;
        log!(
            "key down: key={:?} key_char={:?} mods={} composing={composing} held={} native={}",
            ks.key,
            ks.key_char,
            mods(&ks.modifiers),
            event.is_held,
            plat::native_key(ks)
        );
        if composing {
            // 変換の操作は横取りしない（spec: 変換中の Esc は取り消し、Cmd/Ctrl+Enter は効かない）
            return;
        }
        let secondary = ks.modifiers.secondary(cx);
        if ks.key == "escape" {
            cx.stop_propagation();
            log!("action: hide (Esc)");
            hide(false, self.input.clone(), window, cx);
        } else if ks.key == "enter" && secondary {
            cx.stop_propagation();
            log!("action: copy and hide (Cmd/Ctrl+Enter)");
            hide(true, self.input.clone(), window, cx);
        }
    }
}

impl Render for Draft {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        RENDERS.fetch_add(1, Ordering::Relaxed);
        if let Some(at) = self.pending_show.take() {
            log!("show: first render {:.1} ms after toggle", ms(at));
            window.on_next_frame(move |window, _| {
                log!(
                    "show: first frame {:.1} ms after toggle (active={})",
                    ms(at),
                    window.is_window_active()
                );
            });
        }
        let shell = cx.global::<Shell>();
        let state = self.input.read(cx);
        let status = format!(
            "{:?} / hide={:?} / composing={} / {}",
            shell.opts.kind,
            shell.opts.hide,
            state.is_composing(),
            std::env::consts::OS
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .capture_key_down(cx.listener(Self::on_key))
            .child(Textarea::new(&self.input).flex_1())
            .child(div().text_xs().child(status))
    }
}

fn mods(m: &Modifiers) -> String {
    let mut s = Vec::new();
    if m.control {
        s.push("ctrl");
    }
    if m.alt {
        s.push("alt");
    }
    if m.shift {
        s.push("shift");
    }
    if m.platform {
        s.push("platform");
    }
    if m.function {
        s.push("fn");
    }
    s.join("+")
}

pub fn ms(at: Instant) -> f64 {
    at.elapsed().as_secs_f64() * 1000.
}

/// ほかのアプリに移ったら、少し待ってからまだ外れていれば隠す（spec の 150ms）
fn schedule_blur_hide(cx: &mut App) {
    let shell = cx.global::<Shell>();
    if !shell.opts.hide_on_blur || !shell.focused_once {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        cx.update(|cx| {
            let Some(handle) = cx.global::<Shell>().window else {
                return;
            };
            if cx.global::<Shell>().hidden {
                return;
            }
            let _ = handle.update(cx, |_, window, cx| {
                if !window.is_window_active() {
                    log!("action: hide (blur)");
                    hide_window(false, false, window, cx);
                }
            });
        });
    })
    .detach();
}

/// 書きかけを残して隠し、戻り先のアプリへフォーカスを返す
fn hide(copy: bool, input: Entity<TextareaState>, window: &mut Window, cx: &mut Context<Draft>) {
    hide_input(copy, true, input, window, cx);
}

/// 隠す。`copy` なら書いた内容（未確定の文字を含む）をクリップボードへ入れて空にする。
/// `return_focus` が偽（ほかのアプリに移ったとき）なら、フォーカスは戻さない
fn hide_window(copy: bool, return_focus: bool, window: &mut Window, cx: &mut App) {
    let Some(view) = cx.global::<Shell>().view.clone() else {
        return;
    };
    let input = view.read(cx).input.clone();
    hide_input(copy, return_focus, input, window, cx);
}

/// `hide_window` の本体。Draft を更新している最中（キーの受け口）は Draft を読めないので、入力欄を渡す
fn hide_input(
    copy: bool,
    return_focus: bool,
    input: Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) {
    let (value, composing) = {
        let state = input.read(cx);
        (state.value().to_string(), state.is_composing())
    };
    log!("hide: copy={copy} value={value:?} composing={composing}");
    if copy {
        if !value.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        }
        input.update(cx, |state, cx| state.set_value("", window, cx));
    }
    let shell = cx.global_mut::<Shell>();
    let Some(handle) = shell.window else {
        return;
    };
    let native = shell.native;
    let mode = shell.opts.hide;
    let target = return_focus.then_some(shell.return_target);
    match mode {
        HideMode::Close => {
            shell.kept_text = if copy { String::new() } else { value };
            shell.window = None;
            shell.native = None;
            shell.view = None;
        }
        HideMode::Os => shell.hidden = true,
    }
    plat::hide(handle, native, mode, target, cx);
}

fn toggle(at: Instant, source: &'static str, token: Option<String>, cx: &mut App) {
    log!(
        "toggle from {source} (frontmost={}, token={})",
        plat::frontmost_app(),
        token.is_some()
    );
    let shell = cx.global::<Shell>();
    let (window, native, hidden, kind) =
        (shell.window, shell.native, shell.hidden, shell.opts.kind);
    if let Some(handle) = window
        && !hidden
    {
        // 出ていて前面なら、コピーして隠す。前面でなければ前へ出す（戻り先は今の前面のアプリにする）
        let active = handle
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap_or(false);
        if active {
            let _ = handle.update(cx, |_, window, cx| {
                log!("action: copy and hide (hotkey)");
                hide_window(true, true, window, cx);
            });
            return;
        }
        cx.global_mut::<Shell>().return_target = plat::capture_return_target();
        if let Some(token) = token {
            plat::set_activation_token(token);
        }
        plat::show(handle, native, kind, at, cx);
        return;
    }
    cx.global_mut::<Shell>().return_target = plat::capture_return_target();
    cx.global_mut::<Shell>().focused_once = false;
    if let Some(token) = token {
        plat::set_activation_token(token);
    }
    if let Some(handle) = window {
        // OS の非表示から出す
        cx.global_mut::<Shell>().hidden = false;
        let _ = handle.update(cx, |_, window, cx| {
            if let Some(view) = cx.global::<Shell>().view.clone() {
                view.update(cx, |view, cx| {
                    view.pending_show = Some(at);
                    cx.notify();
                });
                let focus = view.read(cx).input.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
            }
        });
        plat::show(handle, native, kind, at, cx);
        return;
    }
    open(at, cx);
}

fn open(at: Instant, cx: &mut App) {
    let opts = cx.global::<Shell>().opts.clone();
    let kept = cx.global::<Shell>().kept_text.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(560.), px(360.)),
            cx,
        ))),
        window_min_size: Some(size(px(480.), px(300.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Mawok GPUI spike".into()),
            ..Default::default()
        }),
        kind: match opts.kind {
            Kind::Normal => WindowKind::Normal,
            Kind::PopUp => WindowKind::PopUp,
        },
        is_minimizable: false,
        focus: true,
        show: true,
        app_id: Some("mawok-gpui-spike".into()),
        ..Default::default()
    };
    match gpui_kit::open_window(options, cx, |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            log!("action: hide (close button)");
            hide_window(false, true, window, cx);
            false
        });
        cx.new(|cx| Draft::new(&kept, at, window, cx))
    }) {
        Ok((handle, view)) => {
            log!("show: open_window returned {:.1} ms after toggle", ms(at));
            let native = handle
                .update(cx, |_, window, _| plat::native_of(window))
                .ok()
                .flatten();
            let shell = cx.global_mut::<Shell>();
            shell.window = Some(handle);
            shell.native = native;
            shell.view = Some(view);
            shell.hidden = false;
            plat::after_open(handle, native, &opts, cx);
            if opts.kind == Kind::Normal {
                cx.activate(true);
            }
        }
        Err(error) => log!("could not open window: {error:#}"),
    }
}

fn stats(cx: &mut App) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = RENDERS.load(Ordering::Relaxed);
    let before = LAST.swap(now, Ordering::Relaxed);
    let shell = cx.global::<Shell>();
    log!(
        "stats: renders since last={} total={} window={} hidden={} rss={}",
        now - before,
        now,
        shell.window.is_some(),
        shell.hidden,
        plat::rss_text()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args
        .iter()
        .any(|a| a == "--toggle" || a == "--stats" || a == "--quit")
    {
        plat::send_command(&args);
        return;
    }
    let opts = Opts::parse(&args);
    log::init(opts.log_path.as_deref());
    log!("start: {opts:?} pid={}", std::process::id());
    #[cfg(target_os = "macos")]
    if opts.early_nsapp {
        // FIX: 素の NSApplication で作ると共有のアプリがそのクラスになり、gpui-fast が持たせる変数（platform）が
        // 無くて落ちる。gpui-fast が main の前（ctor）に登録する下位クラス GPUIApplication で作る
        // （gpui#134 の再現のリポジトリ ahonn/gpui-nonactivating-ime-repro と同じ形）
        let class = objc2::runtime::AnyClass::get(c"GPUIApplication")
            .expect("gpui-fast registers GPUIApplication before main");
        let _app: *mut objc2::runtime::AnyObject =
            unsafe { objc2::msg_send![class, sharedApplication] };
        log!("GPUIApplication created before GPUI's platform (gpui#134 workaround)");
    }
    let (tx, rx) = async_util::unbounded::<Msg>();
    plat::listen_commands(tx.clone());
    let app = gpui_kit::application();
    app.run(move |cx| {
        gpui_kit::init(cx);
        cx.set_quit_mode(QuitMode::Explicit);
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let hotkeys = register_hotkey(&opts.hotkey, tx.clone());
        let show_at_start = opts.show_at_start;
        cx.set_global(Shell {
            opts,
            window: None,
            native: None,
            view: None,
            hidden: false,
            kept_text: String::new(),
            return_target: Default::default(),
            focused_once: false,
            _hotkeys: hotkeys,
        });
        plat::install_key_monitor();
        cx.spawn(async move |cx| {
            while let Ok(msg) = rx.recv().await {
                cx.update(|cx| match msg {
                    Msg::Toggle { at, source, token } => {
                        log!(
                            "toggle reached GPUI thread {:.1} ms after it was received",
                            ms(at)
                        );
                        toggle(at, source, token, cx)
                    }
                    Msg::Stats => stats(cx),
                    Msg::Quit => cx.quit(),
                });
            }
        })
        .detach();
        let ticker = tx.clone();
        cx.background_executor()
            .spawn(async move {
                loop {
                    smol_timer(Duration::from_secs(30)).await;
                    if ticker.send(Msg::Stats).await.is_err() {
                        break;
                    }
                }
            })
            .detach();
        if show_at_start {
            let _ = tx.send_blocking(Msg::Toggle {
                at: Instant::now(),
                source: "start",
                token: None,
            });
        }
    });
}

async fn smol_timer(d: Duration) {
    // background_executor の外でも待てるよう、スレッドで眠る
    let (tx, rx) = async_util::unbounded::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(d);
        let _ = tx.send_blocking(());
    });
    let _ = rx.recv().await;
}

fn register_hotkey(text: &str, tx: async_util::Sender<Msg>) -> Option<GlobalHotKeyManager> {
    let hotkey: HotKey = match text.parse() {
        Ok(hotkey) => hotkey,
        Err(error) => {
            log!("hotkey {text:?} could not be read: {error}");
            return None;
        }
    };
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(error) => {
            log!("hotkey manager failed: {error}");
            return None;
        }
    };
    if let Err(error) = manager.register(hotkey) {
        log!("hotkey {text:?} could not be registered: {error}");
        return None;
    }
    log!("hotkey {text:?} registered");
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            let _ = tx.send_blocking(Msg::Toggle {
                at: Instant::now(),
                source: "hotkey",
                token: None,
            });
        }
    }));
    Some(manager)
}
