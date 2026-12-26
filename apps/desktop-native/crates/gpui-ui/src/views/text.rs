//! A text in a panel: its header, the panel for searching and going to a line, and the text with its bars.

mod bar;
mod page;

use fdash_app_model::text::{TextAct, TextAxis, TextBody, TextTool, ToolPanelView, ToolView};
use fdash_app_model::{Event, Side};
use gpui::{
    ClickEvent, Context, Div, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use super::Root;
use crate::kit::tool_button;
use crate::theme::Theme;

const FIELD_WIDTH: Pixels = px(200.0);

/// What the pointer holds while its button is down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextHold {
    Selecting(Side),
    /// The thumb of a bar, so far behind its beginning.
    Thumb(Side, TextAxis, Pixels),
}

pub fn text(
    root: &Root,
    side: Side,
    body: TextBody,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let bars = [
        (TextAxis::Down, body.down.clone()),
        (TextAxis::Across, body.across.clone()),
    ];
    let [down, across] =
        bars.map(|(axis, view)| view.map(|view| bar::bar(side, axis, view, theme, cx)));
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(header(side, &body, theme, cx))
        .children(
            body.panel
                .as_ref()
                .map(|panel| tool_panel(root, side, panel, theme, cx)),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(page::page(root, side, body, theme, cx))
                        .children(across),
                )
                .children(down),
        )
}

fn line(theme: &Theme) -> Div {
    let colors = theme.colors;
    div()
        .flex_none()
        .px_2()
        .py_px()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .bg(colors.surface)
        .border_b_1()
        .border_color(colors.border)
}

fn header(side: Side, body: &TextBody, theme: &Theme, cx: &Context<Root>) -> impl IntoElement {
    let colors = theme.colors;
    let muted = |text: &str| div().text_color(colors.muted_fg).child(text.to_owned());
    let retry = ToolView {
        tool: TextTool::Retry,
        text: "Retry",
        label: "Retry",
        key: None,
        is_on: false,
    };
    let note = body.note.as_ref().map(|note| {
        let color = if note.is_failure {
            colors.danger
        } else {
            colors.muted_fg
        };
        let retry = note.is_failure.then(|| tool(side, &retry, theme, cx));
        div()
            .id("text-note")
            .role(Role::Status)
            .aria_label(note.text.clone())
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .text_color(color)
            .child(div().min_w_0().child(note.text.clone()))
            .children(retry)
    });
    line(theme)
        .child(muted(&body.status))
        .child(muted(&body.place))
        .children(note)
        .child(div().flex_1())
        .children(body.tools.iter().map(|view| tool(side, view, theme, cx)))
}

fn tool(side: Side, view: &ToolView, theme: &Theme, cx: &Context<Root>) -> impl IntoElement {
    let label = match view.key {
        Some(key) => format!("{} ({key})", view.label),
        None => view.label.to_owned(),
    };
    let act = TextAct::Tool(view.tool);
    tool_button(
        ("text-tool", view.tool as usize),
        view.text,
        label,
        view.is_on,
        theme,
    )
    .on_click(Root::on::<ClickEvent>(Event::Text { side, act }, cx))
}

fn tool_panel(
    root: &Root,
    side: Side,
    panel: &ToolPanelView,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement {
    let Theme { colors, sizes } = *theme;
    let model = root.model(cx);
    // The app has one field in use: that of the active panel, unless a dialog or a path has it.
    let is_used = model.active_side() == side
        && model
            .edited_text()
            .is_some_and(|edited| edited.label == panel.label);
    let field = root.field.as_ref().filter(|_| is_used);
    let act = TextAct::FieldPressed;
    line(theme)
        .id("text-panel")
        .role(Role::Group)
        .aria_label(panel.label)
        .child(panel.label)
        .child(
            div()
                .id("text-field")
                .w(FIELD_WIDTH)
                .h(sizes.control)
                .px_1p5()
                .flex()
                .items_center()
                .overflow_hidden()
                .rounded(sizes.radius_sm)
                .border_1()
                .border_color(colors.control_border)
                .bg(colors.list_bg)
                .on_mouse_down(
                    MouseButton::Left,
                    Root::on::<MouseDownEvent>(Event::Text { side, act }, cx),
                )
                .map(|place| match field {
                    Some((_, field)) => place.child(field.clone()),
                    None => place.child(panel.text.clone()),
                }),
        )
        .children(panel.tools.iter().map(|view| tool(side, view, theme, cx)))
        .child(
            div()
                .id("text-outcome")
                .role(Role::Status)
                .aria_label(panel.outcome.clone())
                .text_color(colors.muted_fg)
                .child(panel.outcome.clone()),
        )
}
