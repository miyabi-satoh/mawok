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
}
impl Global for DraftState {}

fn now(cx: &App) -> u64 {
    cx.global::<Hooks>().0.now_ms()
}

struct Draft {
    input: Entity<TextareaState>,
    _activation: Subscription,
}

impl Draft {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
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
        window.focus(&input.read(cx).focus_handle(cx), cx);
        let activation = cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                cx.global_mut::<DraftState>().focused_once = true;
            } else {
                schedule_blur(cx);
            }
        });
        Self {
            input,
            _activation: activation,
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let event = crate::keys::from_gpui(event, None, self.input.read(cx).is_composing());
        if keys::is_dismiss_key(&event) {
            cx.stop_propagation();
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

impl Render for Draft {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .capture_key_down(cx.listener(Self::key_down))
            .child(Textarea::new(&self.input).flex_1())
    }
}

fn schedule_blur(cx: &mut App) {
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
    if copy {
        if input.read(cx).is_composing() {
            return;
        }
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
    }
    let at = now(cx);
    let state = cx.global_mut::<DraftState>();
    state.window = None;
    state.hidden_at = Some(at);
    window.remove_window();
    if return_focus {
        cx.global_mut::<Hooks>().0.return_focus();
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
                cx.global_mut::<Hooks>().0.capture_return_target();
                window.activate_window();
            }
        });
        return;
    }
    cx.global_mut::<Hooks>().0.capture_return_target();
    cx.global_mut::<DraftState>().focused_once = false;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(560.), px(360.)),
            cx,
        ))),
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
                hide(false, true, input, window, cx);
            }
            false
        });
        cx.new(|cx| Draft::new(window, cx))
    }) {
        Ok((handle, _)) => {
            cx.global_mut::<DraftState>().window = Some(handle);
            #[cfg(not(target_os = "macos"))]
            cx.activate(true);
        }
        Err(error) => log::error!("couldn't open the text window: {error:#}"),
    }
}
