//! The middle of a panel: rows of a folder, a text, or a notice. Only what is on screen is made.

use std::ops::Range;

use fdash_app_model::view::{BodyView, RowView};
use fdash_app_model::{Event, PageAct, PointerButton, RowKind, RowPress, Side};
use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, InteractiveElement as _, IntoElement,
    ListSizingBehavior, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Render, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle,
    Window, div, prelude::FluentBuilder as _, uniform_list,
};

use super::Root;
use super::panel::COLUMNS;
use super::{image, screen, text};
use crate::kit::{ButtonLook, button, icon, scrollbar};
use crate::theme::Theme;
use crate::web::stage;

/// What the model wants to see: the number of the wish and the row.
pub fn scroll_wish(body: &BodyView) -> Option<(u64, usize)> {
    match body {
        BodyView::List {
            cursor: Some(cursor),
            reveal,
            ..
        } => Some((*reveal, *cursor)),
        _ => None,
    }
}

/// How many whole rows fit; nothing before the list was drawn.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "whole rows, never below zero"
)]
pub fn rows_seen(scroll: &UniformListScrollHandle, row: Pixels) -> Option<usize> {
    let view = scroll.0.borrow().last_item_size?.item.height;
    Some((view / row).floor().max(0.0) as usize)
}

/// Rows on their way to another panel.
#[derive(Debug, Clone)]
struct DraggedRows {
    from: Side,
    text: SharedString,
    theme: Theme,
}

impl Render for DraggedRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let Theme { colors, sizes } = self.theme;
        div()
            .ml_3()
            .mt_3()
            .px_2()
            .py_1()
            .rounded(sizes.radius_md)
            .bg(colors.surface)
            .border_1()
            .border_color(colors.accent)
            .text_color(colors.fg)
            .text_size(sizes.font)
            .child(self.text.clone())
    }
}

pub fn body(
    root: &Root,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let colors = theme.colors;
    let scroll = root.lists.get(side).scroll.clone();
    let drop_bg = colors.drop_bg;
    let frame = div()
        .id(("body", side as usize))
        .relative()
        .flex_1()
        .min_h_0()
        // Without a background: a page below the window shows only where nothing is drawn ([`crate::web::ground`]).
        .on_drop(cx.listener(move |root, dragged: &DraggedRows, window, cx| {
            root.dropped(dragged.from, side, None, window, cx);
        }));
    let content: AnyElement = match root.model(cx).body(side) {
        BodyView::Notice { text, detail } => {
            let detail = detail.map(|detail| div().text_color(colors.muted_fg).child(detail));
            return frame.child(
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(text)
                    .children(detail),
            );
        }
        BodyView::List { rows, .. } => uniform_list(
            ("list", side as usize),
            rows,
            cx.processor(move |root: &mut Root, range: Range<usize>, window, cx| {
                let theme = root.theme(window, cx);
                let first = range.start;
                let rows = root.model(cx).rows(side, range).into_iter().enumerate();
                let is_active = root.model(cx).active_side() == side;
                rows.map(|(at, view)| row(view, first + at, side, is_active, &theme, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&scroll)
        .with_sizing_behavior(ListSizingBehavior::Auto)
        .size_full()
        .into_any_element(),
        BodyView::Page { page, problem } => {
            return match problem {
                Some((text, retry)) => frame.child(page_problem(page, text, retry, theme, cx)),
                None => frame.child(stage(root, page, cx)),
            };
        }
        BodyView::Screen(phase) => {
            return frame.child(screen::screen(root, side, phase, theme, cx));
        }
        BodyView::Image(body) => {
            return frame.child(image::image(root, side, *body, theme, cx));
        }
        BodyView::Text(body) => return frame.child(text::text(root, side, *body, theme, cx)),
    };
    frame
        .role(Role::ListBox)
        .aria_label(root.model(cx).list_label(side))
        .drag_over::<DraggedRows>(move |style, dragged, _, _| {
            if dragged.from == side {
                style
            } else {
                style.bg(drop_bg)
            }
        })
        .child(content)
        .child(scrollbar(scroll, theme))
}

/// Why there is no page, and the way to try again.
fn page_problem(
    page: u64,
    text: String,
    retry: String,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let act = PageAct::Retry;
    let press = Root::on::<ClickEvent>(Event::Page { page, act }, cx);
    div()
        .p_3()
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .child(
            div()
                .id("page-problem")
                .role(Role::Alert)
                .aria_label(text.clone())
                .child(text),
        )
        .child(button("page-retry", retry, ButtonLook::Plain, false, theme).on_click(press))
}

fn row(
    view: RowView,
    index: usize,
    side: Side,
    is_active: bool,
    theme: &Theme,
    cx: &Context<Root>,
) -> Stateful<Div> {
    let Theme { colors, sizes } = *theme;
    let color = match (view.is_marked, view.is_hidden) {
        (true, _) => colors.selected_fg,
        (false, true) => colors.hidden_fg,
        _ => colors.fg,
    };
    let is_folder = view.kind.is_folder();
    let dragged = DraggedRows {
        from: side,
        text: view.text.clone().into(),
        theme: *theme,
    };
    let drop_bg = colors.drop_bg;
    let press = move |button| {
        cx.listener(move |root: &mut Root, event: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            let modifiers = event.modifiers;
            let press = RowPress {
                side,
                row: index,
                button,
                ctrl: modifiers.control || modifiers.platform,
                shift: modifiers.shift,
                clicks: event.click_count,
                is_held: false,
            };
            root.row_pressed(press, window, cx);
        })
    };
    let [extension, size, date] = COLUMNS;
    let cell = |width: Pixels| div().flex_none().w(width).pr_2().truncate();
    div()
        .id(("row", index))
        .role(Role::ListBoxOption)
        .aria_label(view.text.clone())
        .aria_selected(view.is_marked)
        .aria_position_in_set(index + 1)
        .on_mouse_down(MouseButton::Left, press(PointerButton::Primary))
        .on_mouse_down(MouseButton::Middle, press(PointerButton::Middle))
        .on_mouse_down(MouseButton::Right, press(PointerButton::Secondary))
        .when(
            view.kind != RowKind::Parent && view.kind != RowKind::Root,
            |row| row.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone())),
        )
        .when(is_folder, |row| {
            row.drag_over::<DraggedRows>(move |style, _, _, _| style.bg(drop_bg))
                .on_drop(cx.listener(move |root, dragged: &DraggedRows, window, cx| {
                    root.dropped(dragged.from, side, Some(index), window, cx);
                }))
        })
        .relative()
        .w_full()
        .h(sizes.row)
        .px_2()
        .flex()
        .items_center()
        .text_color(color)
        .when(view.is_cursor, |row| row.child(cursor(is_active, theme)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .pr_2()
                .flex()
                .items_center()
                .gap_1p5()
                .child(row_icon(&view, theme))
                .child(div().min_w_0().truncate().child(view.text))
                .children(
                    view.secondary
                        .map(|text| div().flex_none().text_color(colors.muted_fg).child(text)),
                ),
        )
        .child(cell(extension).child(view.extension))
        .child(cell(size).text_right().child(view.size))
        .child(cell(date).child(view.date))
}

/// Behind the row's content, so that it moves nothing.
pub(super) fn cursor(is_active: bool, theme: &Theme) -> Div {
    let colors = theme.colors;
    let frame = div().absolute().inset_0().border_1();
    if is_active {
        frame
            .bg(colors.cursor_bg)
            .border_color(colors.cursor_outline)
    } else {
        frame
            .bg(colors.cursor_inactive_bg)
            .border_dashed()
            .border_color(colors.cursor_inactive_outline)
    }
}

/// A marked row shows a check mark, so that the mark is not told by colour alone.
fn row_icon(view: &RowView, theme: &Theme) -> Div {
    let Theme { colors, sizes } = *theme;
    let place = div().flex_none().relative().size(sizes.icon);
    if view.is_marked {
        return place.child(icon("rowSelected", sizes.icon, colors.selected_mark));
    }
    let color = match view.kind {
        RowKind::Directory | RowKind::Root | RowKind::Parent => colors.accent,
        _ => colors.muted_fg,
    };
    place
        .when(view.kind == RowKind::Directory, |place| {
            place.child(div().absolute().inset_0().child(icon(
                "row-folder-fill",
                sizes.icon,
                colors.folder_fill,
            )))
        })
        .child(
            div()
                .absolute()
                .inset_0()
                .child(icon(view.icon, sizes.icon, color)),
        )
}

impl Root {
    fn dropped(
        &self,
        from: Side,
        to: Side,
        row: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let is_move = window.modifiers().shift;
        self.send(
            Event::Dropped {
                from,
                to,
                row,
                is_move,
            },
            cx,
        );
    }
}
