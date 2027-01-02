//! shadcn neutral の明暗を、入力欄が使う gpui-kit の色へ写す。
use gpui_kit::{
    App, Global, Hsla, Window,
    component::{Theme as KitTheme, ThemeMode},
    rgb, rgba,
};
use mawok_core::{
    config::Theme,
    ui::color::{DEFAULT_TEXT_COLOR_DARK, DEFAULT_TEXT_COLOR_LIGHT},
};

#[derive(Default)]
pub struct SystemAppearance(pub Option<bool>);
impl Global for SystemAppearance {}

/// crates/core に置いた既定の色
pub(crate) fn default_color(value: &str) -> Hsla {
    crate::settings_window::hex_color(value).expect("the default color is #rrggbb")
}

pub fn apply(window: &mut Window, cx: &mut App) {
    let mode = match cx.global::<crate::settings::Settings>().config.theme {
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
        Theme::System => match cx.global::<SystemAppearance>().0 {
            Some(true) => ThemeMode::Dark,
            Some(false) => ThemeMode::Light,
            None => window.appearance().into(),
        },
    };
    KitTheme::change(mode, Some(window), cx);
    KitTheme::update(cx, |theme| {
        let colors = &mut theme.colors;
        if mode == ThemeMode::Dark {
            colors.background = rgb(0x0a0a0a).into();
            colors.foreground = default_color(DEFAULT_TEXT_COLOR_DARK);
            colors.muted = rgb(0x262626).into();
            colors.muted_foreground = rgb(0x929292).into();
            colors.border = rgba(0xffffff1a).into();
            colors.input = rgba(0xffffff26).into();
            colors.ring = rgb(0x737373).into();
        } else {
            colors.background = rgb(0xffffff).into();
            colors.foreground = default_color(DEFAULT_TEXT_COLOR_LIGHT);
            colors.muted = rgb(0xf5f5f5).into();
            colors.muted_foreground = rgb(0x737373).into();
            colors.border = rgb(0xe5e5e5).into();
            colors.input = colors.border;
            colors.ring = rgb(0xa1a1a1).into();
        }
        if cfg!(target_os = "linux") {
            colors.title_bar = colors.background;
            colors.title_bar_border = colors.border;
        }
        colors.caret = colors.foreground;
        // ADR: 選んだ範囲の地の色は、gpui-kit のテーマの色を透かさずに使う。gpui-kit は濃さを 0.3 までに抑え（theme/schema.rs の
        // clamp_alpha）、そのままでは地との明暗比がライト 1.3・ダーク 1.2 で、範囲を見分けにくいため。
        // 入力欄は選んだ範囲を文字より先に塗るので、透かさなくても文字は隠れない
        colors.selection = colors.selection.alpha(1.);
    });
    #[cfg(windows)]
    if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        crate::platform::set_title_bar_dark(window, mode == ThemeMode::Dark, cx);
    }
}

pub fn system_changed(dark: Option<bool>, cx: &mut App) {
    cx.global_mut::<SystemAppearance>().0 = dark;
    if cx.global::<crate::settings::Settings>().config.theme != Theme::System {
        return;
    }
    crate::draft::with_window(cx, apply);
    crate::windows::refresh(cx);
}

#[cfg(target_os = "linux")]
pub fn watch_system(cx: &mut App) {
    use ashpd::desktop::settings::{ColorScheme, Settings};
    use zbus::export::futures_core::Stream;
    let convert = |scheme| match scheme {
        ColorScheme::PreferDark => Some(true),
        ColorScheme::PreferLight => Some(false),
        _ => None,
    };
    cx.spawn(async move |cx| {
        let Ok(settings) = Settings::new().await else {
            return;
        };
        let changes = settings.receive_color_scheme_changed().await.ok();
        if let Ok(scheme) = settings.color_scheme().await {
            cx.update(|cx| system_changed(convert(scheme), cx));
        }
        let Some(changes) = changes else {
            return;
        };
        let mut changes = Box::pin(changes);
        while let Some(scheme) =
            std::future::poll_fn(|context| changes.as_mut().poll_next(context)).await
        {
            cx.update(|cx| system_changed(convert(scheme), cx));
        }
    })
    .detach();
}
