//! Linux で、デスクトップが窓を装飾しないとき（クライアント側の装飾）に出すタイトルバー（docs/platform.md）。
use gpui_kit::{base::TestTextExt as _, component::TitleBar, *};

pub fn wrap(
    content: AnyElement,
    title: &'static str,
    window: &Window,
    close: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    // ADR: アプリが装飾する環境（GNOME の Wayland など）でだけ出す。UI テストは、どの OS でも装飾を切り替えて描けるよう通す
    if !cfg!(any(target_os = "linux", test))
        || !matches!(window.window_decorations(), Decorations::Client { .. })
    {
        return content;
    }
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            TitleBar::new()
                .on_close_window(move |_, window, cx| close(window, cx))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::NORMAL)
                        .child(title)
                        .test_text(title),
                ),
        )
        .child(div().flex_1().min_h_0().child(content))
        .into_any_element()
}
