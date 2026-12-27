//! How the two halves of the window share its width, and the line between the panels that moves it.

use fdash_app_model::{Event, HALF, Side};
use gpui::{
    Context, Div, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, Pixels, Role, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, relative,
};

use super::Root;
use crate::theme::Theme;

/// The line is thin; this much takes the pointer on each side of it.
const GRAB: Pixels = px(4.0);

/// The widths of the left and the right half. The header, the panels and the status lines use the same ones, so all of a
/// side stands in one column.
#[derive(Debug, Clone, Copy)]
pub struct Halves {
    left: f32,
    least: Pixels,
}

impl Halves {
    pub fn of(root: &Root, theme: &Theme, window: &Window, cx: &Context<Root>) -> Self {
        // A window manager may make the window narrower than two panels need.
        let half = window.viewport_size().width / 2.0;
        Self {
            left: root.dragged_split.unwrap_or_else(|| root.model(cx).split()),
            least: theme.sizes.panel_min.min(half),
        }
    }

    /// The left half takes its part, the right one the rest; the layout keeps both from getting too narrow.
    pub fn place(self, side: Side) -> Div {
        match side {
            Side::Left => div().flex_basis(relative(self.left)).flex_shrink(1.0),
            Side::Right => div().flex_1(),
        }
        .min_w(self.least)
    }
}

/// On the left edge of the right panel, over both.
pub fn splitter(root: &Root, theme: &Theme, cx: &Context<Root>) -> impl IntoElement + use<> {
    let accent = theme.colors.accent;
    let line = || div().absolute().top_0().bottom_0().left(GRAB).w_px();
    let is_dragged = root.dragged_split.is_some();
    div()
        .id("splitter")
        .role(Role::Splitter)
        .aria_label(root.model(cx).text("panel.split"))
        .group("splitter")
        .absolute()
        .top_0()
        .bottom_0()
        .left(-GRAB)
        .w(GRAB * 2.0)
        .cursor_col_resize()
        .child(if is_dragged {
            line().bg(accent)
        } else {
            line().group_hover("splitter", move |line| line.bg(accent))
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|root, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if event.click_count == 2 {
                    root.dragged_split = None;
                    root.send(Event::Split(HALF), cx);
                } else {
                    root.dragged_split = Some(root.model(cx).split());
                }
            }),
        )
}

/// Follows the drag wherever the pointer goes; the split is kept when the button is let go.
pub fn follow(area: Stateful<Div>, root: &Root, cx: &Context<Root>) -> Stateful<Div> {
    if root.dragged_split.is_none() {
        return area;
    }
    area.cursor_col_resize()
        .on_mouse_move(cx.listener(|root, event: &MouseMoveEvent, window, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return root.end_split(cx);
            }
            root.dragged_split = Some(event.position.x / window.viewport_size().width);
            cx.notify();
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|root, _, _, cx| root.end_split(cx)),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|root, _, _, cx| root.end_split(cx)),
        )
}

impl Root {
    fn end_split(&mut self, cx: &mut Context<Self>) {
        if let Some(split) = self.dragged_split.take() {
            self.send(Event::Split(split), cx);
        }
    }
}
