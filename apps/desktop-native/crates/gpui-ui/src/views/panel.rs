//! One panel: its path, the heads of its columns, and its list.

use fdash_app_model::view::{ColumnView, Crumb, PathView};
use fdash_app_model::{Event, Side};
use gpui::{
    ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Pixels, Role, StatefulInteractiveElement as _, Styled as _,
    div, prelude::FluentBuilder as _, px,
};

use super::split::{Halves, splitter};
use super::{Root, list};
use crate::kit::embedded_button;
use crate::theme::Theme;

const PATH_HEIGHT: Pixels = px(25.0);
const COLUMNS_HEIGHT: Pixels = px(24.0);
/// Extension, size and date, in the web app's `--fd-details-columns`; the name takes the rest.
pub const COLUMNS: [Pixels; 3] = [px(56.0), px(84.0), px(126.0)];

pub fn panel(
    root: &Root,
    halves: Halves,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let model = root.model(cx);
    let id = side as usize;
    let panel = div()
        .id(("panel", id))
        .role(Role::Region)
        .aria_label(model.panel_label(side))
        .on_mouse_down(
            MouseButton::Left,
            Root::on::<MouseDownEvent>(Event::PanelPressed(side), cx),
        )
        .size_full()
        .flex()
        .flex_col()
        .when(side == Side::Right, |panel| {
            panel.border_l_1().border_color(theme.colors.border)
        })
        .child(path_row(root, side, theme, cx))
        .when(model.has_rows(side), |panel| {
            panel.child(column_heads(model.columns(side), side, theme, cx))
        })
        .child(list::body(root, side, theme, cx));
    halves
        .place(side)
        .relative()
        .h_full()
        .child(panel)
        .when(side == Side::Right, |half| {
            half.child(splitter(root, theme, cx))
        })
}

fn path_row(
    root: &Root,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let model = root.model(cx);
    let Theme { colors, .. } = *theme;
    let is_active = model.active_side() == side;
    let row = div()
        .id(("path", side as usize))
        .role(Role::Navigation)
        .aria_label(
            model
                .text("panel.path")
                .replace("{{panel}}", &model.panel_label(side)),
        )
        .on_mouse_down(
            MouseButton::Right,
            Root::on_at_pointer::<MouseDownEvent>(Event::PathMenu(side), cx),
        )
        .flex_none()
        .h(PATH_HEIGHT)
        .px_2()
        .flex()
        .items_center()
        .bg(if is_active {
            colors.pathbar_active_bg
        } else {
            colors.pathbar_bg
        })
        .border_b_1()
        .border_color(colors.border);
    let crumbs = match model.path(side) {
        PathView::Edited { .. } => {
            return row.children(root.field.as_ref().map(|(_, field)| field.clone()));
        }
        PathView::Crumbs(crumbs) => crumbs,
    };
    let mut parts = Vec::new();
    for (index, crumb) in crumbs.into_iter().enumerate() {
        if index > 1 {
            parts.push(
                div()
                    .px_px()
                    .text_color(colors.muted_fg)
                    .child("/")
                    .into_any_element(),
            );
        }
        parts.push(crumb_button(crumb, index, side, theme, cx).into_any_element());
    }
    let command = |id: &'static str, command: &str, icon_name: &str| {
        let action = model.button(command);
        embedded_button(id, icon_name, action.text, theme).on_click(cx.listener(
            move |root, _: &ClickEvent, _, cx| {
                root.send(Event::PanelPressed(side), cx);
                root.send(Event::Run(action.command.clone()), cx);
            },
        ))
    };
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .children(parts),
    )
    .child(div().flex_none().flex().gap_2().children([
        command("edit-path", "path.edit", "editPath"),
        command("home", "navigate.home", "home"),
    ]))
}

fn crumb_button(
    crumb: Crumb,
    index: usize,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let colors = theme.colors;
    let color = if crumb.is_current {
        colors.fg
    } else {
        colors.muted_fg
    };
    div()
        .id(("crumb", index))
        .role(Role::Button)
        .aria_label(crumb.text.clone())
        .on_click(Root::on::<ClickEvent>(
            Event::CrumbPressed {
                side,
                place: crumb.place,
            },
            cx,
        ))
        .flex_none()
        .px_px()
        .rounded(theme.sizes.radius_sm)
        .text_color(if crumb.is_ahead {
            color.opacity(0.6)
        } else {
            color
        })
        .when(crumb.is_current || index == 0, |crumb| {
            crumb.font_weight(FontWeight::BOLD)
        })
        .hover(move |style| style.bg(colors.hover_bg))
        .child(crumb.text)
}

fn column_heads(
    columns: Vec<ColumnView>,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let colors = theme.colors;
    let heads = columns.into_iter().enumerate().map(|(index, column)| {
        let arrow = column
            .descending
            .map(|descending| if descending { " ▼" } else { " ▲" });
        let head = div()
            .id(("column", index))
            .role(Role::ColumnHeader)
            .aria_label(column.text.clone())
            .on_click(cx.listener(move |root, _: &ClickEvent, _, cx| {
                root.send(Event::PanelPressed(side), cx);
                root.send(Event::SortBy(column.key), cx);
            }))
            .h_full()
            .px_2()
            .flex()
            .items_center()
            .text_color(if arrow.is_some() {
                colors.columns_sort_fg
            } else {
                colors.muted_fg
            })
            .hover(move |style| style.bg(colors.columns_hover_bg))
            .child(format!("{}{}", column.text, arrow.unwrap_or_default()));
        match index.checked_sub(1).and_then(|index| COLUMNS.get(index)) {
            Some(width) => head.flex_none().w(*width),
            None => head.flex_1().min_w_0().overflow_hidden(),
        }
    });
    div()
        .flex_none()
        .h(COLUMNS_HEIGHT)
        .flex()
        .bg(colors.columns_bg)
        .border_b_1()
        .border_color(colors.border)
        .children(heads)
}
