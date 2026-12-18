//! Linux で、デスクトップが窓を装飾しないとき（クライアント側の装飾）に出すタイトルバー（docs/platform.md）。
use gpui_kit::{base::TestTextExt as _, component::TitleBar, prelude::FluentBuilder as _, *};

/// `pressed` は、タイトルバーで左ボタンを押した（`true`）・離した（`false`）ときに呼ぶ。
/// TitleBar は押した後の最初の動きで窓の移動（`start_window_move`）を始めるので、その前に知らせる
pub fn wrap(
    content: AnyElement,
    title: &'static str,
    window: &Window,
    close: impl Fn(&mut Window, &mut App) + 'static,
    pressed: Option<fn(bool, &mut App)>,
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
        // 窓を動かしている間は、デスクトップがポインターを掴む。ボタンを押していない動きが届いたら、動かし終えている
        .when_some(pressed, |this, pressed| {
            this.on_mouse_move(move |event, _, cx| {
                if event.pressed_button.is_none() {
                    pressed(false, cx);
                }
            })
        })
        .child(
            div()
                .flex_shrink_0()
                // capture の段で拾い、TitleBar やその中のボタンが止めても届くようにする
                .when_some(pressed, |this, pressed| {
                    this.capture_any_mouse_down(move |event, _, cx| {
                        if event.button == MouseButton::Left {
                            pressed(true, cx);
                        }
                    })
                    .capture_any_mouse_up(move |event, _, cx| {
                        if event.button == MouseButton::Left {
                            pressed(false, cx);
                        }
                    })
                })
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
                ),
        )
        .child(div().flex_1().min_h_0().child(content))
        .into_any_element()
}
