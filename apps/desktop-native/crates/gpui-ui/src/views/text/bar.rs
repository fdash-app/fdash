//! A bar of a text. Its thumb stands where the model says, so it fits a file of any size without knowing its rows.

use fdash_app_model::Side;
use fdash_app_model::text::{BarAct, BarView, TextAct, TextAxis};
use gpui::{
    Along as _, App, Axis, Bounds, Context, Entity, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Styled as _, Window,
    canvas, div, fill, point, prelude::FluentBuilder as _, px, size,
};

use super::TextHold;
use super::page::{hold, send};
use crate::theme::Theme;
use crate::views::Root;

const THICKNESS: Pixels = px(14.0);
const INSET: Pixels = px(2.0);
const LEAST: Pixels = px(24.0);
/// The thumb of a file whose rows are not known.
const FIXED: Pixels = px(40.0);

const fn axis_of(axis: TextAxis) -> Axis {
    match axis {
        TextAxis::Down => Axis::Vertical,
        TextAxis::Across => Axis::Horizontal,
    }
}

/// The way of a thumb along its bar.
#[derive(Debug, Clone, Copy)]
struct Way {
    axis: Axis,
    from: Pixels,
    room: Pixels,
    thumb: Pixels,
    /// Where the thumb begins.
    at: Pixels,
}

impl Way {
    #[expect(clippy::cast_possible_truncation, reason = "GPUI measures in f32")]
    fn of(view: &BarView, axis: Axis, bar: Bounds<Pixels>) -> Self {
        let length = bar.size.along(axis);
        let thumb = view
            .share
            .map_or(FIXED, |share| (length * share as f32).max(LEAST))
            .min(length);
        let (from, room) = (bar.origin.along(axis), length - thumb);
        let at = from + room * view.position.clamp(0.0, 1.0) as f32;
        Self {
            axis,
            from,
            room,
            thumb,
            at,
        }
    }

    /// The position of the thumb when it begins at `at`.
    fn position(self, at: Pixels) -> f64 {
        f64::from((at - self.from) / self.room.max(px(1.0))).clamp(0.0, 1.0)
    }

    fn bounds(self, bar: Bounds<Pixels>) -> Bounds<Pixels> {
        let (long, across) = (self.thumb, THICKNESS - INSET * 2.0);
        match self.axis {
            Axis::Vertical => Bounds::new(point(bar.left() + INSET, self.at), size(across, long)),
            Axis::Horizontal => Bounds::new(point(self.at, bar.top() + INSET), size(long, across)),
        }
    }
}

pub fn bar(
    side: Side,
    axis: TextAxis,
    view: BarView,
    label: Option<String>,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let root = cx.entity();
    let colors = theme.colors;
    let is_held = label.is_some();
    let label = label.map(|text| {
        div()
            .absolute()
            .right(THICKNESS + px(12.0))
            .top(gpui::relative(0.5))
            .px_2()
            .py_1()
            .rounded(theme.sizes.radius_sm)
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border)
            .whitespace_nowrap()
            .child(text)
    });
    let way_axis = axis_of(axis);
    div()
        .relative()
        .flex_none()
        .bg(colors.surface)
        .border_color(colors.border)
        .map(|bar| match axis {
            TextAxis::Down => bar.w(THICKNESS).h_full().border_l_1(),
            TextAxis::Across => bar.h(THICKNESS).w_full().border_t_1(),
        })
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |bounds, hitbox, window, _| {
                    let way = Way::of(&view, way_axis, bounds);
                    let is_over = is_held || hitbox.is_hovered(window);
                    let color = colors.muted_fg.opacity(if is_over { 1.0 } else { 0.6 });
                    let thumb = fill(way.bounds(bounds), color);
                    window.paint_quad(thumb.corner_radii(THICKNESS / 2.0 - INSET));
                    listen(&root, side, axis, way, bounds, window);
                },
            )
            .size_full(),
        )
        .children(label)
}

fn listen(
    root: &Entity<Root>,
    side: Side,
    axis: TextAxis,
    way: Way,
    bar: Bounds<Pixels>,
    window: &mut Window,
) {
    let act = move |root: &Entity<Root>, act: BarAct, cx: &mut App| {
        send(root, side, TextAct::Bar(axis, act), cx);
    };
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
        let is_here = event.button == MouseButton::Left && bar.contains(&event.position);
        if !phase.bubble() || !is_here {
            return;
        }
        let behind = event.position.along(way.axis) - way.at;
        if behind >= px(0.0) && behind <= way.thumb {
            hold(&owner, Some(TextHold::Thumb(side, axis, behind)), cx);
        } else {
            let forward = behind > px(0.0);
            act(&owner, BarAct::Page { forward }, cx);
        }
        cx.stop_propagation();
    });
    let grab = move |root: &Entity<Root>, cx: &App| match root.read(cx).text_hold {
        Some(TextHold::Thumb(of, along, behind)) if (of, along) == (side, axis) => Some(behind),
        _ => None,
    };
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        let Some(behind) = grab(&owner, cx).filter(|_| phase.bubble()) else {
            return;
        };
        if event.pressed_button == Some(MouseButton::Left) {
            let at = event.position.along(way.axis) - behind;
            act(&owner, BarAct::Drag(way.position(at)), cx);
        } else {
            hold(&owner, None, cx);
            act(&owner, BarAct::Drop, cx);
        }
    });
    let owner = root.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() && grab(&owner, cx).is_some() {
            hold(&owner, None, cx);
            act(&owner, BarAct::Drop, cx);
        }
    });
}
