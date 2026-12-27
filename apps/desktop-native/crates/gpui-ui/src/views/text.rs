//! A text in a panel: its header, the panel for searching and going to a line, and the text with its bars.

mod bar;
mod page;

use fdash_app_model::text::{TextAct, TextAxis};
use fdash_app_model::view::{TextToolButton, TextToolPanel, TextView, TextWords};
use fdash_app_model::{Event, Side};
use gpui::{
    ClickEvent, Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use super::Root;
use crate::kit::{tool_button, tool_line};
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
    view: TextView,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let TextView { words, body } = view;
    let bars = [
        (TextAxis::Down, body.down.clone(), words.bar.clone()),
        (TextAxis::Across, body.across.clone(), None),
    ];
    let [down, across] = bars
        .map(|(axis, view, label)| view.map(|view| bar::bar(side, axis, view, label, theme, cx)));
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(header(side, &words, theme, cx))
        .children(
            words
                .panel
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

fn header(side: Side, words: &TextWords, theme: &Theme, cx: &Context<Root>) -> impl IntoElement {
    let colors = theme.colors;
    let muted = |text: &str| div().text_color(colors.muted_fg).child(text.to_owned());
    let note = words.note.as_ref().map(|note| {
        let color = if note.retry.is_some() {
            colors.danger
        } else {
            colors.muted_fg
        };
        let retry = note.retry.as_ref().map(|view| tool(side, view, theme, cx));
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
    tool_line(theme)
        .child(muted(&words.status))
        .child(muted(&words.place))
        .children(note)
        .child(div().flex_1())
        .children(words.tools.iter().map(|view| tool(side, view, theme, cx)))
}

fn tool(side: Side, view: &TextToolButton, theme: &Theme, cx: &Context<Root>) -> impl IntoElement {
    let act = TextAct::Tool(view.tool);
    tool_button(
        ("text-tool", view.tool as usize),
        view.text.clone(),
        view.label.clone(),
        view.is_on,
        theme,
    )
    .on_click(Root::on::<ClickEvent>(Event::Text { side, act }, cx))
}

fn tool_panel(
    root: &Root,
    side: Side,
    panel: &TextToolPanel,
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
    tool_line(theme)
        .id("text-panel")
        .role(Role::Group)
        .aria_label(panel.label.clone())
        .child(panel.label.clone())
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
