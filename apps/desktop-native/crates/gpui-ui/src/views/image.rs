//! An image in a panel: its header, and the picture where the model says.

use fdash_app_model::image::{
    Extent, ImageAct, ImageBody, ImageStage, ImageTool, ImageToolView, PlacedPicture,
};
use fdash_app_model::{Event, Side};
use gpui::{
    App, Bounds, ClickEvent, ContentMask, Context, Corners, Entity, Hitbox, HitboxBehavior,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Point, Role, ScrollEvent,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, size,
};

use super::Root;
use crate::kit::{tool_button, tool_line};
use crate::theme::Theme;

/// Holds `Fit · 1000 %`, so that the buttons before it never move.
const ZOOM_WIDTH: Pixels = px(78.0);
/// What a line of the wheel moves.
const WHEEL_LINE: Pixels = px(40.0);

/// An image while its button is down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageHold {
    side: Side,
    from: Point<Pixels>,
    last: Point<Pixels>,
}

pub fn image(
    root: &Root,
    side: Side,
    body: ImageBody,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let stage = div()
        .id(("image-stage", side as usize))
        .role(Role::Image)
        .aria_label(body.name.clone())
        .flex_1()
        .min_h_0()
        .child(stage(root, side, &body, cx));
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(header(side, &body, theme, cx))
        .child(stage)
}

fn header(side: Side, body: &ImageBody, theme: &Theme, cx: &Context<Root>) -> impl IntoElement {
    let colors = theme.colors;
    let group = |tools: &[ImageToolView]| {
        let tools = tools.iter().map(|view| tool(side, view, theme, cx));
        div().flex_none().flex().gap_1().children(tools)
    };
    let status = |id: &'static str, label: &'static str, text: &str| {
        div()
            .id(id)
            .role(Role::Status)
            .aria_label(format!("{label}: {text}"))
            .text_color(colors.muted_fg)
            .child(text.to_owned())
    };
    let retry = ImageToolView {
        tool: ImageTool::Retry,
        text: "Retry",
        label: "Retry",
        key: "",
        is_enabled: true,
    };
    let note = body.note.as_ref().map(|note| {
        let retry = note.can_retry.then(|| tool(side, &retry, theme, cx));
        div()
            .id("image-note")
            .role(Role::Status)
            .aria_label(note.text.clone())
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .text_color(if note.is_failure {
                colors.danger
            } else {
                colors.muted_fg
            })
            .child(div().min_w_0().child(note.text.clone()))
            .children(retry)
    });
    tool_line(theme)
        .child(group(&body.steps))
        .child(
            status("image-position", "Position", &body.position)
                .flex_1()
                .min_w_0()
                .truncate(),
        )
        .child(group(&body.zooms))
        .child(
            status("image-zoom", "Zoom", &body.zoom)
                .flex_none()
                .min_w(ZOOM_WIDTH),
        )
        .children(note)
}

fn tool(side: Side, view: &ImageToolView, theme: &Theme, cx: &Context<Root>) -> impl IntoElement {
    let label = match view.key {
        "" => view.label.to_owned(),
        key => format!("{} ({key})", view.label),
    };
    let act = ImageAct::Tool(view.tool);
    let id = ("image-tool", view.tool as usize);
    let press = Root::on::<ClickEvent>(Event::Image { side, act }, cx);
    tool_button(id, view.text, label, false, theme).map(|button| match view.is_enabled {
        true => button.on_click(press),
        false => button.opacity(0.5),
    })
}

fn stage(
    root: &Root,
    side: Side,
    body: &ImageBody,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let known = body.stage;
    let drawn = body.drawn.as_ref();
    let drawn =
        drawn.and_then(|place| Some((place.clone(), root.pictures.get(place.picture.number)?)));
    let root = cx.entity();
    let told = root.clone();
    canvas(
        move |bounds, window, cx| {
            let stage = ImageStage {
                size: Extent::new(bounds.size.width.into(), bounds.size.height.into()),
                ratio: f64::from(window.scale_factor()),
            };
            if known != Some(stage) {
                cx.defer(move |cx| send(&told, side, ImageAct::Sized(stage), cx));
            }
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        },
        move |bounds, hitbox, window, _| {
            if let Some((place, image)) = drawn {
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    // One that cannot be painted leaves its place empty.
                    let at = bounds_of(&place, bounds);
                    let _ = window.paint_image(at, at, Corners::default(), image, 0, false);
                });
            }
            listen(&root, side, hitbox, window);
        },
    )
    .size_full()
}

#[expect(clippy::cast_possible_truncation, reason = "GPUI measures in f32")]
fn bounds_of(place: &PlacedPicture, stage: Bounds<Pixels>) -> Bounds<Pixels> {
    let length = |value: f64| px(value as f32);
    Bounds::new(
        stage.origin + point(length(place.x), length(place.y)),
        size(length(place.width), length(place.height)),
    )
}

fn send(root: &Entity<Root>, side: Side, act: ImageAct, cx: &mut App) {
    root.update(cx, |root, cx| root.send(Event::Image { side, act }, cx));
}

fn hold(root: &Entity<Root>, held: Option<ImageHold>, cx: &mut App) {
    root.update(cx, |root, _| root.image_hold = held);
}

fn listen(root: &Entity<Root>, side: Side, hitbox: Hitbox, window: &mut Window) {
    let over = hitbox.clone();
    let owner = root.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase.bubble() && over.should_handle_scroll(window) {
            let by = event.delta.pixel_delta(WHEEL_LINE);
            let (x, y) = (f64::from(-by.x), f64::from(-by.y));
            send(&owner, side, ImageAct::Scrolled { x, y }, cx);
            cx.stop_propagation();
        }
    });
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && event.button == MouseButton::Left && hitbox.is_hovered(window) {
            let at = event.position;
            let held = ImageHold {
                side,
                from: at,
                last: at,
            };
            hold(&owner, Some(held), cx);
            let act = if event.click_count == 2 {
                ImageAct::DoubleClicked
            } else {
                ImageAct::Pressed
            };
            send(&owner, side, act, cx);
            cx.stop_propagation();
        }
    });
    let held = move |root: &Entity<Root>, cx: &App| {
        root.read(cx).image_hold.filter(|held| held.side == side)
    };
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        let Some(before) = held(&owner, cx).filter(|_| phase.bubble()) else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // Let go outside of the window.
            return hold(&owner, None, cx);
        }
        let last = event.position;
        hold(&owner, Some(ImageHold { last, ..before }), cx);
        let (x, y) = distance(before.last, last);
        send(&owner, side, ImageAct::Dragged { x, y }, cx);
    });
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if let Some(before) = held(&owner, cx).filter(|_| phase.bubble()) {
            hold(&owner, None, cx);
            let (x, y) = distance(before.from, event.position);
            send(&owner, side, ImageAct::Released { x, y }, cx);
        }
    });
}

fn distance(from: Point<Pixels>, to: Point<Pixels>) -> (f64, f64) {
    let by = to - from;
    (by.x.into(), by.y.into())
}
