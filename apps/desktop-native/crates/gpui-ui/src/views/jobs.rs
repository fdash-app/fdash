//! The jobs: a row of chips for those that are not done, and the list of all.

use fdash_app_model::{Event, JobKind, JobTile};
use gpui::{
    ClickEvent, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
    relative,
};

use super::bars::LINE_HEIGHT;
use super::{Root, header};
use crate::kit::{embedded_button, icon};
use crate::theme::Theme;
use crate::web::covering;

pub fn bar(root: &Root, theme: &Theme, cx: &Context<Root>) -> Option<impl IntoElement + use<>> {
    let Theme { colors, sizes } = *theme;
    let model = root.model(cx);
    let jobs = model.job_bar(root.now(cx));
    if jobs.is_empty() {
        return None;
    }
    let chips = jobs.into_iter().map(|job| {
        tile(root, job, "chip", theme, cx)
            .flex_1()
            .min_w(sizes.chip_min)
            .max_w(sizes.chip_max)
    });
    let bar = div()
        .id("jobs-bar")
        .role(Role::Region)
        .aria_label(model.text("jobs.bar"))
        .flex_none()
        .px_1p5()
        .py_1()
        .flex()
        .gap_1p5()
        .overflow_hidden()
        .bg(colors.statusbar_bg)
        .border_t_1()
        .border_color(colors.border)
        .children(chips);
    Some(bar)
}

pub fn list(root: &Root, theme: &Theme, cx: &Context<Root>) -> Option<impl IntoElement + use<>> {
    let colors = theme.colors;
    let model = root.model(cx);
    let jobs = model.job_list()?;
    let is_empty = jobs.is_empty();
    let rows = jobs.into_iter().map(|job| {
        let status = job.status.clone();
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(tile(root, job, "job", theme, cx).w_full())
            .child(
                div()
                    .pl_2()
                    .text_color(colors.muted_fg)
                    .text_size(theme.sizes.meta)
                    .child(status),
            )
    });
    let clear = model.button("jobs.clearFinished");
    let close = model.button("jobs.toggle");
    let drawer = div()
        .id("jobs-list")
        .role(Role::Region)
        .aria_label(model.text("jobs.title"))
        .occlude()
        .size_full()
        .flex()
        .flex_col()
        .bg(colors.surface)
        .border_l_1()
        .border_color(colors.border)
        .shadow_lg()
        .child(
            div()
                .flex_none()
                .px_3()
                .py_2()
                .flex()
                .items_center()
                .gap_2()
                .border_b_1()
                .border_color(colors.border)
                .child(
                    div()
                        .flex_1()
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(model.text("jobs.title")),
                )
                .when(clear.is_enabled, |head| {
                    head.child(
                        embedded_button("clear", "clearFinished", clear.text, theme)
                            .on_click(Root::on::<ClickEvent>(Event::Run(clear.command), cx)),
                    )
                })
                .child(
                    embedded_button("close-jobs", "dismiss", close.text, theme)
                        .on_click(Root::on::<ClickEvent>(Event::Run(close.command), cx)),
                ),
        )
        .child(
            div()
                .id("jobs-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_2()
                .flex()
                .flex_col()
                .gap_2()
                .when(is_empty, |list| {
                    list.text_color(colors.muted_fg)
                        .child(model.text("jobs.empty"))
                })
                .children(rows),
        );
    let place = covering(root, cx)
        .absolute()
        .top(header::HEIGHT)
        .bottom(LINE_HEIGHT * 2.0)
        .right_0()
        .w(px(364.0));
    Some(place.child(drawer))
}

fn tile(
    root: &Root,
    job: JobTile,
    shape: &str,
    theme: &Theme,
    cx: &Context<Root>,
) -> Stateful<Div> {
    let Theme { colors, sizes } = *theme;
    let (bg, fg, edge) = match job.kind {
        JobKind::NotStarted | JobKind::Asking => {
            (colors.job_waiting_bg, colors.fg, colors.job_chip_border)
        }
        JobKind::Failed => (
            colors.job_failed_bg,
            colors.danger,
            colors.job_failed_border,
        ),
        JobKind::PartlyDone => (colors.job_chip_bg, colors.fg, colors.job_partial_fg),
        JobKind::Cancelled => (colors.job_chip_bg, colors.muted_fg, colors.job_chip_border),
        _ => (colors.job_chip_bg, colors.fg, colors.job_chip_border),
    };
    let fill = match job.kind {
        JobKind::Done => Some((1.0, colors.job_progress_bg)),
        JobKind::PartlyDone => Some((1.0, colors.job_partial_bg)),
        _ => job
            .fraction
            .map(|fraction| (fraction, colors.job_progress_bg)),
    };
    let marker = match job.kind {
        JobKind::Queued => Some(("queued", colors.muted_fg)),
        JobKind::Done => Some(("done", colors.accent)),
        JobKind::PartlyDone => Some(("partial", colors.job_partial_fg)),
        JobKind::Cancelled => Some(("cancel", colors.muted_fg)),
        _ => None,
    };
    let button =
        |id: &'static str, command: Option<&'static str>, own_icon: Option<&'static str>| {
            let command = command?;
            let action = root.model(cx).button(command);
            let icon_name = own_icon.map_or(action.icon, str::to_owned);
            let event = Event::RunJob {
                command: command.to_owned(),
                job: job.id.clone(),
            };
            Some(
                embedded_button(id, &icon_name, action.text, theme)
                    .on_click(Root::on::<ClickEvent>(event, cx)),
            )
        };
    let lead = button("lead", job.lead, None);
    let end = button("end", job.end, Some("dismiss"));
    #[expect(clippy::cast_possible_truncation, reason = "a share of a width")]
    let fill = fill.map(|(share, color)| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(relative(share as f32))
            .rounded(sizes.radius_md)
            .bg(color)
    });
    div()
        .id(gpui::ElementId::Name(format!("{shape}-{}", job.id).into()))
        .role(Role::Group)
        .aria_label(job.label)
        .aria_description(job.status)
        .relative()
        .h(sizes.chip)
        .px_1()
        .flex()
        .items_center()
        .gap_1()
        .overflow_hidden()
        .rounded(sizes.radius_md)
        .bg(bg)
        .text_color(fg)
        .children(fill)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(sizes.radius_md)
                .border_1()
                .border_color(edge),
        )
        .children(lead)
        .children(marker.map(|(name, color)| icon(name, sizes.inline_icon, color)))
        .child(div().flex_1().min_w_0().pl_1().truncate().child(job.text))
        .children(end)
}
