//! The tables and the cards of a described screen.

use fdash_app_model::screen::{Card, Cell, Column, ScreenAction, Table, TableRow};
use gpui::{
    Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::{ScreenView, column, name, row};
use crate::kit::icon;
use crate::theme::Theme;

impl ScreenView {
    pub(super) fn table(&self, id: &str, table: &Table, cx: &Context<Self>) -> Div {
        let Theme { colors, sizes } = self.theme;
        let frame = div()
            .flex()
            .flex_col()
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(colors.border);
        let frame = frame.overflow_hidden();
        if table.row_count == 0 {
            let empty = table.empty.as_ref();
            let empty = empty.map(|(title, children)| {
                column()
                    .child(title.clone())
                    .children(self.all(children, cx))
            });
            return frame.p_3().text_color(colors.muted_fg).children(empty);
        }
        let titles = table
            .columns
            .iter()
            .map(|column| cell_of(column).child(column.title.clone()));
        let head = row()
            .gap_0()
            .h(px(24.0))
            .bg(colors.columns_bg)
            .border_b_1()
            .border_color(colors.border);
        let rows = self
            .screen
            .rows(id)
            .map(|(_, row)| self.row(id, table, row, cx).into_any_element());
        frame
            .child(
                head.text_color(colors.muted_fg)
                    .children(titles)
                    .children(self.room_of_actions(id, table, cx)),
            )
            .children(rows)
    }

    fn row(
        &self,
        id: &str,
        table: &Table,
        view: &TableRow,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let Theme { colors, sizes } = self.theme;
        let key = || view.key.clone();
        let cells = table
            .columns
            .iter()
            .zip(&view.cells)
            .map(|(column, cell)| self.cell(column, cell));
        let actions = view.actions.iter().map(|(action, button)| {
            let press = ScreenAction::Press {
                id: id.to_owned(),
                action: Some((key(), action.clone())),
            };
            self.button(&format!("{id}/{}/{action}", view.key), button, press, cx)
        });
        let click = if view.opens {
            Some(ScreenAction::Open {
                id: id.to_owned(),
                row: key(),
            })
        } else {
            table.follows_cursor.then(|| ScreenAction::Cursor {
                id: id.to_owned(),
                row: key(),
            })
        };
        div()
            .id(name(&format!("{id}/{}", view.key)))
            .role(Role::Row)
            .min_h(sizes.row)
            .flex()
            .items_center()
            .when(view.is_heading, |row| {
                row.bg(colors.columns_bg).font_weight(FontWeight::BOLD)
            })
            .when_some(click, |row, action| {
                row.hover(move |style| style.bg(colors.hover_bg))
                    .on_click(Self::tells(action, cx))
            })
            .children(cells)
            .children(actions)
            .children(
                view.actions
                    .is_empty()
                    .then(|| self.room_of_actions(id, table, cx))
                    .flatten(),
            )
    }

    /// The room the buttons of a row take, for the lines without them, so that columns stand below each other.
    fn room_of_actions(&self, id: &str, table: &Table, cx: &Context<Self>) -> Option<Div> {
        let (_, view) = self
            .screen
            .rows(id)
            .max_by_key(|(_, view)| view.actions.len())?;
        let buttons = view.actions.iter().map(|(action, button)| {
            let press = ScreenAction::Press {
                id: id.to_owned(),
                action: None,
            };
            self.button(&format!("{id}//{action}"), button, press, cx)
        });
        (table.row_count > 0 && !view.actions.is_empty())
            .then(|| div().flex().h_0().invisible().children(buttons))
    }

    fn cell(&self, column: &Column, cell: &Cell) -> Div {
        let colors = self.theme.colors;
        let tone = cell.tone.map(|tone| self.tone(tone));
        let below = cell.error.clone().map(|error| (error, colors.danger));
        let below = below.or_else(|| cell.info.clone().map(|info| (info, colors.muted_fg)));
        let was = cell
            .was
            .clone()
            .map(|was| div().line_through().text_color(colors.muted_fg).child(was));
        let line = div()
            .flex()
            .items_center()
            .gap_1()
            .when(column.is_number, gpui::Styled::justify_end);
        let line = line
            .children(tone.map(|(sign, color)| icon(sign, self.theme.sizes.inline_icon, color)))
            .children(was)
            .child(div().min_w_0().truncate().child(cell.text.clone()));
        let below = below.map(|(text, color)| {
            div()
                .text_size(self.theme.sizes.meta)
                .text_color(color)
                .child(text)
        });
        cell_of(column).py_0p5().child(line).children(below)
    }

    pub(super) fn card(
        &self,
        id: &str,
        card: &Card,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let Theme { colors, sizes } = self.theme;
        let open = ScreenAction::Open {
            id: id.to_owned(),
            row: card.key.clone(),
        };
        let edge = if card.is_selected {
            colors.accent
        } else {
            colors.border
        };
        let quiet = |text: &String| div().text_color(colors.muted_fg).child(text.clone());
        div()
            .id(name(&format!("{id}/{}", card.key)))
            .role(Role::ListBoxOption)
            .aria_label(card.title.clone())
            .aria_selected(card.is_selected)
            .on_click(Self::tells(open, cx))
            .p_2()
            .flex()
            .flex_col()
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(edge)
            .when(card.is_selected, |frame| frame.bg(colors.accent_tint))
            .hover(move |style| style.bg(colors.hover_bg))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(card.title.clone()),
            )
            .children(card.subtitle.as_ref().map(quiet))
            .children(card.text.as_ref().map(quiet))
            .children((!card.facts.is_empty()).then(|| quiet(&card.facts.join(" · "))))
    }
}

/// The room of a column, the same in the head and in the rows.
fn cell_of(column: &Column) -> Div {
    let cell = div()
        .px_2()
        .min_w_0()
        .when(column.is_number, gpui::Styled::text_right);
    match (column.is_wide, column.fits || column.is_number) {
        (true, _) => cell.flex_1().flex_basis(px(200.0)),
        (_, true) => cell.flex_none().w(px(90.0)),
        _ => cell.flex_1(),
    }
}
