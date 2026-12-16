//! テキストウィンドウの表示・非表示と入力欄の操作。
use std::time::Duration;

use gpui_kit::{
    component::input::{Textarea, TextareaState},
    *,
};
use mawok_core::{
    draft_keys::{DraftAction, Platform},
    draft_window::{self, BlurCheck},
    text,
    ui::keys,
};

use crate::{hooks::Hooks, settings::Settings};

#[derive(Default)]
pub struct DraftState {
    pub window: Option<AnyWindowHandle>,
    pub input: Option<Entity<TextareaState>>,
    hidden_at: Option<u64>,
    focused_once: bool,
    #[cfg(target_os = "linux")]
    last_size: Option<Size<Pixels>>,
}
impl Global for DraftState {}

fn now(cx: &App) -> u64 {
    cx.global::<Hooks>().0.now_ms()
}

struct Draft {
    input: Entity<TextareaState>,
    _activation: Subscription,
    _appearance: Subscription,
    escape_composing: bool,
}

impl Draft {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        apply_theme(window, cx);
        let input = cx
            .global::<DraftState>()
            .input
            .clone()
            .unwrap_or_else(|| cx.new(|cx| TextareaState::new(window, cx)));
        let clear = draft_window::should_clear_on_show(
            true,
            false,
            cx.global::<DraftState>().hidden_at,
            cx.global::<Settings>().config.clear_text_after.duration(),
            now(cx),
        );
        if clear {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.global_mut::<DraftState>().input = Some(input.clone());
        // 窓の通知は、開く処理から戻る前にも届く。通知の受け口が今の窓かを見分けられるよう、ここで覚える
        cx.global_mut::<DraftState>().window = Some(window.window_handle());
        window.focus(&input.read(cx).focus_handle(cx), cx);
        let activation = cx.observe_window_activation(window, |_, window, cx| {
            // 閉じている途中の前の窓の通知で、作成し直した窓の状態を変えない（隠すと、窓を閉じるより先に状態から外す）
            if cx.global::<DraftState>().window != Some(window.window_handle()) {
                return;
            }
            if window.is_window_active() {
                cx.global_mut::<DraftState>().focused_once = true;
            } else {
                schedule_blur(cx);
            }
        });
        let appearance =
            cx.observe_window_appearance(window, |_, window, cx| apply_theme(window, cx));
        Self {
            input,
            _activation: activation,
            _appearance: appearance,
            escape_composing: false,
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let code = crate::platform::physical_code(&event.keystroke);
        let was_composing = std::mem::take(&mut self.escape_composing);
        let event = crate::keys::from_gpui(
            event,
            code,
            was_composing || self.input.read(cx).is_composing(),
        );
        if keys::is_dismiss_key(&event) {
            cx.stop_propagation();
            log::info!("dismiss");
            hide(false, true, self.input.clone(), window, cx);
        } else if keys::draft_action_for(
            &event,
            &cx.global::<Settings>().config.text_window_keys,
            Platform::current(),
        ) == Some(DraftAction::Copy)
        {
            cx.stop_propagation();
            hide(true, true, self.input.clone(), window, cx);
        }
    }
}

pub(crate) fn apply_theme(window: &mut Window, cx: &mut App) {
    crate::theme::apply(window, cx);
}

impl Render for Draft {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .capture_action(
                cx.listener(|this, _: &gpui_kit::base::input::Escape, _, cx| {
                    // FIX: gpui-base は Escape の action で変換を解除してからキーを伝える。
                    this.escape_composing = this.input.read(cx).is_composing();
                    cx.propagate();
                }),
            )
            .capture_key_down(cx.listener(Self::key_down))
            .child(Textarea::new(&self.input).flex_1())
    }
}

pub(crate) fn schedule_blur(cx: &mut App) {
    let Some(handle) = cx.global::<DraftState>().window else {
        return;
    };
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        cx.update(|cx| {
            if cx.global::<DraftState>().window != Some(handle) {
                return;
            }
            let _ = handle.update(cx, |_, window, cx| {
                let state = cx.global::<DraftState>();
                let check = BlurCheck {
                    enabled: cx.global::<Settings>().config.hide_text_window_on_blur,
                    visible: state.window.is_some(),
                    focused_since_shown: state.focused_once,
                    focused: window.is_window_active(),
                    settings_focused: false,
                    settings_opening: false,
                    file_dialog_open: false,
                };
                if draft_window::should_hide_on_blur(check)
                    && let Some(input) = cx.global::<DraftState>().input.clone()
                {
                    log::info!("hide on blur");
                    hide(false, false, input, window, cx);
                }
            });
        });
    })
    .detach();
}

fn hide(
    copy: bool,
    return_focus: bool,
    input: Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) {
    // FIX: Windows の IME は、変換を残したまま前面がほかのアプリへ移ると、残りを確定して入力欄へ送る。入力欄は窓を作り直しても残るので、
    // 変換中にコピーして空にした入力欄に、未確定だった文字が確定して戻る。前面を戻す前に変換を取り消す
    #[cfg(windows)]
    let cancel_composition = (copy && input.read(cx).is_composing())
        .then(|| crate::platform::composition_canceller(window))
        .flatten();
    if copy {
        // 変換中のホットキーは、未確定の文字も含めてコピーする（仕様のテキストウィンドウ 8）。未確定の文字は値に入っている。
        // 変換中のコピーのキーは、キーの受け口が変換の操作として扱い、ここへ来ない
        let value = input.read(cx).value().to_string();
        let config = &cx.global::<Settings>().config;
        let replaced = text::apply_replacements(&value, &config.replacements);
        let widened = text::convert_widths(&replaced, &config.char_widths);
        let unified = text::unify_punctuation(&widened, config.punctuation_style);
        let value = if config.trim_trailing_whitespace {
            text::trim_trailing_whitespace(&unified)
        } else {
            unified.as_ref()
        };
        let conceal = config.exclude_from_clipboard_history;
        if !value.is_empty()
            && let Err(error) = cx.global_mut::<Hooks>().0.copy(value, conceal)
        {
            log::error!("couldn't write to clipboard: {error}");
            return;
        }
        input.update(cx, |input, cx| input.set_value("", window, cx));
        log::info!("commit");
    }
    let at = now(cx);
    #[cfg(windows)]
    crate::window_state::save(
        &cx.global::<Settings>()
            .device_path
            .with_file_name("window-state.json"),
        window.window_bounds().get_bounds(),
    );
    #[cfg(target_os = "linux")]
    let last_size = window.bounds().size;
    let state = cx.global_mut::<DraftState>();
    state.window = None;
    state.hidden_at = Some(at);
    #[cfg(target_os = "linux")]
    {
        state.last_size = Some(last_size);
    }
    let handle = window.window_handle();
    // ADR: 窓を閉じて作り直し、IME の確定が隠した後に残るのを防ぐ。
    // FIX: 窓を閉じる操作で発生する OS の通知が GPUI を再入しないよう、受け口から戻ってから閉じる。
    cx.spawn(async move |cx| {
        #[cfg(windows)]
        if let Some(cancel) = cancel_composition {
            cancel();
        }
        #[cfg(not(target_os = "macos"))]
        if return_focus {
            let effect = cx.update(|cx| cx.global_mut::<Hooks>().0.return_focus());
            effect();
        }
        cx.update(|cx| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        });
        #[cfg(target_os = "macos")]
        if return_focus {
            let effect = cx.update(|cx| cx.global_mut::<Hooks>().0.return_focus());
            effect();
        }
    })
    .detach();
}

pub fn show(cx: &mut App) {
    if let Some(handle) = cx.global::<DraftState>().window {
        let _ = handle.update(cx, |_, window, cx| {
            if !window.is_window_active() {
                log::info!("show text window");
                cx.global_mut::<Hooks>().0.capture_return_target();
                if cx.global::<Hooks>().0.use_native_window() {
                    crate::platform::bring_to_front(window, cx);
                } else {
                    window.activate_window();
                }
            }
        });
        return;
    }
    toggle(cx);
}

pub fn tray_toggle(cx: &mut App) {
    if let Some(handle) = cx.global::<DraftState>().window {
        let _ = handle.update(cx, |_, window, cx| {
            if let Some(input) = cx.global::<DraftState>().input.clone() {
                log::info!("dismiss (tray)");
                // フォーカスがなければ隠すだけにする。利用者はすでにほかのアプリを使っていて、戻すとそこから前面を奪うため
                // （docs/platform.md「常駐」のトレイの項）
                let return_focus = window.is_window_active();
                hide(false, return_focus, input, window, cx);
            }
        });
    } else {
        show(cx);
    }
}

pub fn toggle(cx: &mut App) {
    if let Some(handle) = cx.global::<DraftState>().window {
        let _ = handle.update(cx, |_, window, cx| {
            if window.is_window_active() {
                if let Some(input) = cx.global::<DraftState>().input.clone() {
                    hide(true, true, input, window, cx);
                }
            } else {
                log::info!("show text window");
                cx.global_mut::<Hooks>().0.capture_return_target();
                if cx.global::<Hooks>().0.use_native_window() {
                    crate::platform::bring_to_front(window, cx);
                } else {
                    window.activate_window();
                }
            }
        });
        return;
    }
    cx.global_mut::<Hooks>().0.capture_return_target();
    cx.global_mut::<DraftState>().focused_once = false;
    #[cfg(target_os = "linux")]
    let initial_size = cx
        .global::<DraftState>()
        .last_size
        .unwrap_or(size(px(560.), px(360.)));
    #[cfg(not(target_os = "linux"))]
    let initial_size = size(px(560.), px(360.));
    let initial_bounds = Bounds::centered(None, initial_size, cx);
    #[cfg(windows)]
    let initial_bounds = crate::window_state::load(
        &cx.global::<Settings>()
            .device_path
            .with_file_name("window-state.json"),
    )
    .map(|bounds| crate::window_state::to_workspace(bounds, cx))
    .unwrap_or(initial_bounds);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(initial_bounds)),
        window_min_size: Some(size(px(480.), px(300.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Mawok".into()),
            ..Default::default()
        }),
        kind: if cfg!(target_os = "macos") {
            WindowKind::PopUp
        } else {
            WindowKind::Normal
        },
        is_minimizable: false,
        ..Default::default()
    };
    match gpui_kit::open_window(options, cx, |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            if let Some(input) = cx.global::<DraftState>().input.clone() {
                log::info!("dismiss");
                hide(false, true, input, window, cx);
            }
            false
        });
        cx.new(|cx| Draft::new(window, cx))
    }) {
        Ok((handle, _)) => {
            log::info!("show text window");
            cx.global_mut::<DraftState>().window = Some(handle);
            let topmost = cx.global::<Settings>().config.text_window_always_on_top;
            let pointer_display = cx.global::<Settings>().config.text_window_display
                == mawok_core::config::TextWindowDisplay::Pointer;
            if cx.global::<Hooks>().0.use_native_window() {
                let _ = handle.update(cx, |_, window, cx| {
                    crate::platform::after_open(window, topmost, pointer_display, cx)
                });
            }
            #[cfg(not(target_os = "macos"))]
            cx.activate(true);
        }
        Err(error) => {
            cx.global_mut::<DraftState>().window = None;
            log::error!("couldn't open the text window: {error:#}");
        }
    }
}
