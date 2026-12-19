//! キーや読み上げでフォーカスが移った先を、スクロールする区画の見える所に出す。
//! FIX: GPUI はフォーカスが移ってもスクロールしない（入力欄だけが、自分の場所を `request_autoscroll` で伝える）。
//! 送らないと、Tab で移った先が見えず、読み上げの「押す」も効かない（GPUI は見えていない要素を押さない）。
use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, Entity, FocusHandle, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, RenderOnce, ScrollHandle, Window, px,
};

/// 見える所に出すときに、区画の端との間に空ける長さ。フォーカスリングが切れない幅にする
const MARGIN: Pixels = px(8.);

struct State {
    /// 中にフォーカスがあるかを見るための印。フォーカスは受けない
    handle: FocusHandle,
    last: Option<FocusHandle>,
}

/// 中へフォーカスが移ったら、この範囲を見える所に出すよう `container` に頼む要素
#[derive(IntoElement)]
pub struct Target {
    id: ElementId,
    child: AnyElement,
}

/// `child` の中へフォーカスが移ったら、`child` の全体を見える所に出す。入れ子なら内側を優先する
pub fn target(id: impl Into<ElementId>, child: impl IntoElement) -> Target {
    Target {
        id: id.into(),
        child: child.into_any_element(),
    }
}

impl RenderOnce for Target {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id, cx, |_, cx| State {
            handle: cx.focus_handle(),
            last: None,
        });
        Wrapper {
            child: self.child,
            role: Role::Target(state),
        }
    }
}

/// `target` の頼みを受けてスクロールする区画。`scroll` は `child` に付けたもの
pub fn container(scroll: &ScrollHandle, child: impl IntoElement) -> impl IntoElement {
    Wrapper {
        child: child.into_any_element(),
        role: Role::Container(scroll.clone()),
    }
}

enum Role {
    Target(Entity<State>),
    Container(ScrollHandle),
}

struct Wrapper {
    child: AnyElement,
    role: Role,
}

impl Element for Wrapper {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Role::Target(state) = &self.role {
            let handle = state.read(cx).handle.clone();
            window.set_focus_handle(&handle, cx);
        }
        self.child.prepaint(window, cx);
        let inner = window.take_autoscroll();
        match &self.role {
            Role::Target(state) => {
                let moved = moved_into(state, bounds, window, cx);
                if let Some(request) = inner.or(moved.then_some(bounds)) {
                    window.request_autoscroll(request);
                }
            }
            Role::Container(scroll) => {
                let Some(request) = inner else {
                    return;
                };
                let offset = revealed(scroll.offset().y, scroll.bounds(), request);
                if offset != scroll.offset().y {
                    let mut next = scroll.offset();
                    next.y = offset;
                    scroll.set_offset(next);
                    let view = window.current_view();
                    cx.defer(move |cx| cx.notify(view));
                }
            }
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// この範囲の中へフォーカスが移ったところか。移ったときだけにする。描くたびに頼むと、利用者がほかの所へ送れなくなるため
fn moved_into(
    state: &Entity<State>,
    bounds: Bounds<Pixels>,
    window: &Window,
    cx: &mut App,
) -> bool {
    let inside = state.read(cx).handle.contains_focused(window, cx);
    let focused = window.focused(cx).filter(|_| inside);
    if state.read(cx).last == focused {
        return false;
    }
    // 描いている途中なので、描き直しを呼ぶ notify はしない
    state.update(cx, |state, _| state.last.clone_from(&focused));
    // マウスで押した所は見えている。押した物がその場で動かないよう、送らない
    let clicked = !window.last_input_was_keyboard() && bounds.contains(&window.mouse_position());
    focused.is_some() && !clicked
}

/// `target` が区画の見える所に入るスクロールの位置。すでに見えていれば変えない。入りきらなければ上の端を見せる
fn revealed(offset: Pixels, view: Bounds<Pixels>, target: Bounds<Pixels>) -> Pixels {
    let above = view.top() + MARGIN - target.top();
    let below = target.bottom() + MARGIN - view.bottom();
    if above > px(0.) {
        (offset + above).min(px(0.))
    } else if below > px(0.) {
        offset - below.min(-above)
    } else {
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, size};

    fn area(top: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(top)), size(px(100.), px(height)))
    }

    #[test]
    fn 見えない所だけを端に余白を残して出す() {
        let view = area(0., 100.);
        assert_eq!(revealed(px(-50.), view, area(20., 30.)), px(-50.));
        assert_eq!(revealed(px(-50.), view, area(120., 30.)), px(-108.));
        assert_eq!(revealed(px(-50.), view, area(-30., 20.)), px(-12.));
        // 先頭より上へは送らない
        assert_eq!(revealed(px(0.), view, area(0., 20.)), px(0.));
        // 入りきらないものは上の端をそろえる
        assert_eq!(revealed(px(0.), view, area(60., 300.)), px(-52.));
    }
}
