//! Linux で、デスクトップが窓を装飾しないとき（クライアント側の装飾）に出すタイトルバー（docs/platform.md）。
use gpui_kit::{base::TestTextExt as _, component::TitleBar, prelude::FluentBuilder as _, *};

/// 窓の端から内側へ、押すと大きさの変更が始まる幅。gpui-component の WindowBorder の帯（枠線の内と外へ 4 px ずつ）を覆う
const RESIZE_BAND: Pixels = px(4.);

/// `pressed` は、タイトルバーか窓の端で左ボタンを押した（`true`）・離した（`false`）ときに呼ぶ。
/// TitleBar は押した後の最初の動きで窓の移動（`start_window_move`）を、WindowBorder は端を押すと大きさの変更
/// （`start_window_resize`）を始めるので、その前に知らせる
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
        .when_some(pressed, |this, pressed| {
            this.relative().child(watch_frame(pressed))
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

/// 窓の端を押したことと、ボタンを離したことを知らせる。影と枠線は `wrap` の要素の外にあるので、窓に届く操作をそのまま見る
fn watch_frame(pressed: fn(bool, &mut App)) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let inside = bounds.inset(RESIZE_BAND);
            // capture の段で拾い、WindowBorder が大きさの変更を始める前に知らせる
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture
                    && event.button == MouseButton::Left
                    && !inside.contains(&event.position)
                {
                    pressed(true, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    pressed(false, cx);
                }
            });
            // ドラッグの間は、デスクトップがポインターを掴む。ボタンを押していない動きが届いたら、終えている
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.pressed_button.is_none() {
                    pressed(false, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
