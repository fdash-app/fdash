//! The lines at the bottom: the status of each panel, the function keys, and a message above them.

use fdash_app_model::{Event, MessageTone, Side};
use gpui::{
    ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Role, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
    px,
};

use super::Root;
use super::split::Halves;
use crate::kit::{embedded_button, icon};
use crate::theme::Theme;
use crate::web::covering;

pub const LINE_HEIGHT: Pixels = px(28.0);

pub fn status_lines(
    root: &Root,
    halves: Halves,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let model = root.model(cx);
    let Theme { colors, sizes } = *theme;
    let line = |side: Side| {
        let view = model.status(side);
        let filter = view.filter.map(|text| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_color(colors.accent)
                .child(icon("filter", sizes.inline_icon, colors.accent))
                .child(text)
        });
        halves
            .place(side)
            .id(("status", side as usize))
            .role(Role::Status)
            .aria_label(view.text.clone())
            .h_full()
            .px_2()
            .flex()
            .items_center()
            .gap_3()
            .when(side == Side::Right, |line| {
                line.border_l_1().border_color(colors.border)
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(colors.muted_fg)
                    .child(view.text),
            )
            .children(filter)
            .child(div().flex_1())
            .when(side == Side::Right, |line| {
                line.child(jobs_button(model.text("jobs.all"), theme, cx))
            })
    };
    div()
        .flex_none()
        .h(LINE_HEIGHT)
        .flex()
        .bg(colors.statusbar_bg)
        .border_t_1()
        .border_color(colors.border)
        .children(Side::BOTH.map(line))
}

fn jobs_button(text: String, theme: &Theme, cx: &Context<Root>) -> impl IntoElement + use<> {
    let Theme { colors, sizes } = *theme;
    div()
        .id("all-jobs")
        .role(Role::Button)
        .aria_label(text.clone())
        .on_click(Root::on::<ClickEvent>(
            Event::Run("jobs.toggle".to_owned()),
            cx,
        ))
        .px_1()
        .flex()
        .items_center()
        .gap_1()
        .rounded(sizes.radius_md)
        .hover(move |style| style.bg(colors.hover_bg))
        .child(icon("jobs", sizes.icon, colors.fg))
        .child(text)
}

pub fn function_keys(root: &Root, theme: &Theme, cx: &Context<Root>) -> impl IntoElement + use<> {
    let Theme { colors, sizes } = *theme;
    let keys = root
        .model(cx)
        .function_keys()
        .into_iter()
        .enumerate()
        .map(|(index, action)| {
            let color = if action.is_enabled {
                colors.fg
            } else {
                colors.muted_fg.opacity(0.7)
            };
            div()
                .id(("function-key", index))
                .role(Role::Button)
                .aria_label(action.text.clone())
                .when(action.is_enabled, |key| {
                    key.hover(move |style| style.bg(colors.hover_bg))
                        .on_click(Root::on::<ClickEvent>(Event::Run(action.command), cx))
                })
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .when(index > 0, |key| {
                    key.border_l_1().border_color(colors.border)
                })
                .text_color(color)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(action.hint.unwrap_or_default()),
                )
                .child(icon(&action.icon, sizes.icon, color))
                .child(action.text)
        });
    div()
        .flex_none()
        .h(LINE_HEIGHT)
        .flex()
        .bg(colors.statusbar_bg)
        .border_t_1()
        .border_color(colors.border)
        .children(keys)
}

pub fn message(root: &Root, theme: &Theme, cx: &Context<Root>) -> Option<impl IntoElement + use<>> {
    let Theme { colors, sizes } = *theme;
    let view = root.model(cx).message()?;
    let edge = match view.tone {
        MessageTone::Info => colors.border,
        MessageTone::Error => colors.danger,
    };
    let card =
        div()
            .id("message")
            .role(Role::Alert)
            .aria_label(view.text.clone())
            .occlude()
            .max_w(px(560.0))
            .pl_3()
            .pr_1p5()
            .py_1p5()
            .flex()
            .items_center()
            .gap_2()
            .rounded(sizes.radius_lg)
            .bg(colors.surface)
            .border_1()
            .border_color(edge)
            .shadow_md()
            .child(div().min_w_0().child(view.text))
            .child(
                embedded_button("dismiss", "dismiss", view.dismiss_label, theme)
                    .on_click(Root::on::<ClickEvent>(Event::MessageDismissed, cx)),
            );
    Some(
        covering(root, cx)
            .absolute()
            .left_0()
            .right_0()
            .bottom(LINE_HEIGHT * 2.0 + px(8.0))
            .flex()
            .justify_center()
            .child(card),
    )
}
