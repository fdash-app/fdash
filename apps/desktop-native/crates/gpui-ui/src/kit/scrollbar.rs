//! A thin bar that shows where in a list the view is, and moves it when dragged.

use gpui::{
    App, Bounds, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Styled as _,
    UniformListScrollHandle, Window, canvas, fill, point, px, size,
};

use crate::theme::Theme;

const WIDTH: Pixels = px(8.0);
const LEAST: Pixels = px(24.0);

/// For the right edge of the element that holds the list.
pub fn scrollbar(handle: UniformListScrollHandle, theme: &Theme) -> impl IntoElement + use<> {
    let color = theme.colors.control_border;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let Some((thumb, room)) = thumb_of(&handle, bounds) else {
                return;
            };
            window.paint_quad(fill(thumb, color.opacity(0.6)).corner_radii(WIDTH / 2.0));
            follow_pointer(handle, bounds, room, window);
        },
    )
    .absolute()
    .top_0()
    .right_0()
    .w(WIDTH)
    .h_full()
}

/// The thumb, and how far it can go; `None` when everything is in view.
fn thumb_of(
    handle: &UniformListScrollHandle,
    bar: Bounds<Pixels>,
) -> Option<(Bounds<Pixels>, Pixels)> {
    let state = handle.0.borrow();
    let sizes = state.last_item_size?;
    let (view, whole) = (sizes.item.height, sizes.contents.height);
    if whole <= view {
        return None;
    }
    let height = (bar.size.height * (view / whole)).max(LEAST);
    let room = bar.size.height - height;
    let share = (-state.base_handle.offset().y / (whole - view)).clamp(0.0, 1.0);
    let top = bar.top() + room * share;
    Some((
        Bounds::new(point(bar.left(), top), size(WIDTH, height)),
        room,
    ))
}

fn follow_pointer(
    handle: UniformListScrollHandle,
    bar: Bounds<Pixels>,
    room: Pixels,
    window: &mut Window,
) {
    let go_to = move |y: Pixels| {
        let state = handle.0.borrow();
        let Some(sizes) = state.last_item_size else {
            return;
        };
        let hidden = sizes.contents.height - sizes.item.height;
        let share = ((y - bar.top() - LEAST / 2.0) / room.max(px(1.0))).clamp(0.0, 1.0);
        let offset = state.base_handle.offset();
        state
            .base_handle
            .set_offset(point(offset.x, -hidden * share));
    };
    let press = go_to.clone();
    window.on_mouse_event(
        move |event: &MouseDownEvent, phase, window: &mut Window, cx: &mut App| {
            if phase.bubble() && event.button == MouseButton::Left && bar.contains(&event.position)
            {
                press(event.position.y);
                window.refresh();
                cx.stop_propagation();
            }
        },
    );
    window.on_mouse_event(
        move |event: &MouseMoveEvent, phase, window: &mut Window, _: &mut App| {
            // Dragged as long as the pointer stays by the bar.
            let near = Bounds::new(
                point(bar.left() - px(40.0), bar.top()),
                bar.size + size(px(80.0), px(0.0)),
            );
            let is_dragged =
                event.pressed_button == Some(MouseButton::Left) && near.contains(&event.position);
            if phase.bubble() && is_dragged && bar.contains(&point(bar.left(), event.position.y)) {
                go_to(event.position.y);
                window.refresh();
            }
        },
    );
}
