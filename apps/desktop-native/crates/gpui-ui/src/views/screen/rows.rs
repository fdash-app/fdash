//! One row of a table of a screen.

use fdash_app_model::ScreenAct;
use fdash_app_model::screen::Id;
use fdash_app_model::screen::drawn::{RowView, Ticked};
use gpui::{
    Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Role, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, rems,
};

use super::table::{Columns, action_place, cell_of, sign_of, tick_place};
use super::{Draw, name};
use crate::kit::{embedded_button, icon};
use crate::views::Root;
use crate::views::list::cursor;

/// The buttons of a row show up under the pointer and at the cursor.
const ROW: &str = "row";

pub(super) fn row(draw: &Draw, table: &Id, at: i64, columns: &Columns) -> impl IntoElement + use<> {
    let colors = draw.theme.colors;
    let room = draw.screen.room(table);
    let hands = draw.screen.hands(table);
    let (cursor_at, column) = hands.map_or((0, None), |hands| hands.cursor(draw.view));
    let is_used = draw.has_part_focus(table);
    let is_cursor = cursor_at == at;
    let line = div()
        .id(name(table, at))
        .group(ROW)
        .role(Role::Row)
        .aria_position_in_set(usize::try_from(at + 1).unwrap_or_default())
        .relative()
        .w_full()
        .h(columns.height)
        .pl_1()
        .pr_2()
        .flex()
        .items_center();
    let Some(view) = draw.model.screen_row(draw.screen, table, at, &room) else {
        // It comes from the plugin once it is on the screen.
        let line = line.text_color(colors.muted_fg).child("…");
        return line.when(is_cursor, |line| line.child(cursor(is_used, &draw.theme)));
    };
    let is_selected = !columns.has_ticks && view.ticked == Some(Ticked::Yes);
    let under_pointer = if is_selected {
        colors.selected_bg
    } else {
        colors.hover_bg
    };
    let on_cell = column.filter(|_| !view.is_heading);
    let menu = ScreenAct::Menu {
        id: table.clone(),
        at,
    };
    line.aria_selected(view.ticked == Some(Ticked::Yes))
        .on_mouse_down(MouseButton::Left, draw.press(table, at, None))
        .on_mouse_down(
            MouseButton::Right,
            draw.on_at_pointer::<MouseDownEvent>(menu.clone()),
        )
        .hover(move |style| style.bg(under_pointer))
        .when(view.is_heading, |line| {
            line.bg(colors.columns_bg).font_weight(FontWeight::BOLD)
        })
        .when(is_selected, |line| line.bg(colors.selected_bg))
        .when(is_cursor, |line| {
            let line = line.children(draw.mark(is_used));
            if on_cell.is_some() {
                line.when(!is_selected, |line| line.bg(colors.hover_bg))
            } else {
                line.child(cursor(is_used, &draw.theme))
            }
        })
        .when(columns.has_ticks, |line| {
            line.child(draw.tick(table, at, &view))
        })
        .children(draw.cells(table, at, &view, columns, on_cell.filter(|_| is_cursor)))
        .when(columns.has_actions, |line| {
            let place = action_place();
            let problem = view.problem.as_ref();
            let sign = problem.map(|_| icon("error", draw.theme.sizes.inline_icon, colors.danger));
            let more = view.has_actions.then(|| {
                let label = draw.text("screens.rowActions");
                let more = embedded_button(
                    name(table, format!("{at} more")),
                    "more",
                    label,
                    &draw.theme,
                );
                let more = more.when(!is_cursor, |more| {
                    more.invisible().group_hover(ROW, |style| style.visible())
                });
                more.on_mouse_down(
                    MouseButton::Left,
                    draw.on_at_pointer::<MouseDownEvent>(menu),
                )
            });
            line.child(place.children(sign).children(more))
        })
}

impl Draw<'_, '_> {
    /// A press on a row; the second click opens it.
    fn press(
        &self,
        table: &Id,
        at: i64,
        column: Option<usize>,
    ) -> impl Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static {
        let (side, table) = (self.side, table.clone());
        self.cx
            .listener(move |root: &mut Root, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let act = ScreenAct::Row {
                    table: table.clone(),
                    at,
                    column,
                    ctrl: event.modifiers.control || event.modifiers.platform,
                    shift: event.modifiers.shift,
                    opens: event.click_count == 2,
                };
                root.send(fdash_app_model::Event::Screen { side, act }, cx);
            })
    }

    fn tick(&self, table: &Id, at: i64, view: &RowView) -> Div {
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let Some(ticked) = view.ticked else {
            return tick_place();
        };
        let (side, table) = (self.side, table.clone());
        let press = self
            .cx
            .listener(move |root: &mut Root, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let act = ScreenAct::Tick {
                    table: table.clone(),
                    at,
                    shift: event.modifiers.shift,
                };
                root.send(fdash_app_model::Event::Screen { side, act }, cx);
            });
        let mark = div()
            .size(sizes.icon)
            .rounded(sizes.radius_sm)
            .border_1()
            .border_color(colors.control_border)
            .on_mouse_down(MouseButton::Left, press);
        tick_place().child(match ticked {
            Ticked::No => mark,
            Ticked::Yes => {
                mark.bg(colors.accent)
                    .child(icon("done", sizes.inline_icon, colors.accent_fg))
            }
            Ticked::Some => mark.bg(colors.accent_tint).text_center().child("–"),
        })
    }

    fn fold(&self, table: &Id, at: i64, is_collapsed: bool) -> Stateful<Div> {
        let (sign, key) = if is_collapsed {
            ("submenu", "screens.expand")
        } else {
            ("expand", "screens.collapse")
        };
        let act = ScreenAct::FoldRow {
            table: table.clone(),
            at,
        };
        let id = name(table, format!("{at} fold"));
        let fold = embedded_button(id, sign, self.text(key), &self.theme);
        fold.on_mouse_down(MouseButton::Left, self.on::<MouseDownEvent>(act))
    }

    fn cells(
        &self,
        table: &Id,
        at: i64,
        view: &RowView,
        columns: &Columns,
        cursor_column: Option<usize>,
    ) -> Vec<Stateful<Div>> {
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let quiet = |text: &str| {
            let line = div().truncate().text_size(sizes.meta);
            line.font_weight(FontWeight::NORMAL)
                .text_color(colors.muted_fg)
                .child(text.to_owned())
        };
        let lead = || {
            #[expect(clippy::cast_precision_loss, reason = "a few levels")]
            let level =
                (view.level > 0).then(|| div().flex_none().w(rems(1.4 * view.level as f32)));
            let fold = view
                .collapsed
                .map(|is_collapsed| self.fold(table, at, is_collapsed));
            (level, fold)
        };
        let value = |index: usize| {
            let cell = view.cells.get(index);
            let sign = sign_of(view, index, &self.theme);
            let was = cell.and_then(|cell| cell.was.clone()).map(|was| {
                let was = div().min_w_0().truncate().line_through().child(was);
                was.text_color(colors.muted_fg)
            });
            let text = cell.map(|cell| cell.text.clone()).unwrap_or_default();
            let line = div().min_w_0().flex().items_center().gap_1();
            line.when_some(sign, |line, (sign, color)| {
                line.text_color(color).children(sign)
            })
            .children(was)
            .child(div().min_w_0().truncate().child(text))
        };
        if view.is_heading {
            let info = view.cells.first().and_then(|cell| cell.info.as_deref());
            let (level, fold) = lead();
            let cell = div().id(name(table, format!("{at} heading")));
            let cell = cell.flex_1().min_w_0().flex().items_center().gap_2();
            let cell = cell.children(level).children(fold).child(value(0));
            return vec![cell.children(info.map(quiet))];
        }
        let edited = self
            .screen
            .editor(table)
            .filter(|editor| editor.edit.index == at);
        let edited = edited.map(|editor| editor.edit.column);
        let columns = columns.wide.iter().zip(&columns.is_number).enumerate();
        let cells = columns.filter_map(|(index, (wide, is_number))| {
            let cell = cell_of((*wide)?, *is_number);
            let cell = cell.id(name(table, format!("{at} {index}")));
            let cell = cell.role(Role::GridCell).relative().gap_1();
            if let Some(field) = self.field.filter(|_| edited == Some(index)) {
                return Some(cell.child(div().flex_1().min_w_0().child(field.clone())));
            }
            let info = view.cells.get(index).and_then(|cell| cell.info.as_deref());
            let below = (index == 0 && !view.below.is_empty()).then_some(view.below.as_str());
            let (level, fold) = if index == 0 { lead() } else { (None, None) };
            let lines = div().min_w_0().flex().flex_col();
            let lines = lines.when(!is_number, gpui::Styled::flex_1);
            let lines = lines.when(*is_number, gpui::Styled::items_end);
            let lines = lines.line_height(gpui::relative(1.25)).child(value(index));
            Some(
                cell.on_mouse_down(MouseButton::Left, self.press(table, at, Some(index)))
                    .when(cursor_column == Some(index), |cell| {
                        cell.child(cursor(self.has_part_focus(table), &self.theme))
                    })
                    .children(level)
                    .children(fold)
                    .child(lines.children(below.or(info).map(quiet))),
            )
        });
        cells.collect()
    }
}
