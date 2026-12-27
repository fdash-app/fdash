//! A table of a screen: its head and its rows, of which only those on the screen are made.

use std::ops::Range;
use std::rc::Rc;

use fdash_app_model::ScreenAct;
use fdash_app_model::screen::arrange::{ColumnAway, is_fit_column};
use fdash_app_model::screen::drawn::RowView;
use fdash_app_model::screen::{Id, cell_text};
use fdash_contracts::{
    ScreenColumnKind, ScreenColumnWidth, ScreenElementTable, ScreenElementTableEmpty,
};
use gpui::{
    ClickEvent, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Role, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rems,
    uniform_list,
};

use super::places::rows_shown;
use super::rows::row;
use super::{Draw, column, name};
use crate::kit::{icon, scrollbar};
use crate::theme::Theme;
use crate::views::Root;

const HEAD: Pixels = px(24.0);
/// As the web app's rows of two lines and those with a picture.
const TALL: Pixels = px(36.0);
/// A table among other parts shows all of its rows, up to so many.
const MOST_AMONG_OTHERS: i64 = 20;
/// The width of a letter in rem, and the most a column takes that is as wide as what it shows.
const LETTER: f32 = 0.56;
const MOST_FIT: f32 = 18.0;

/// How wide a column is; `None`: it has no place.
#[derive(Clone, Copy)]
pub(super) enum Wide {
    /// As wide as what it shows, but it gives way down to the least width first; both in rem.
    Fit { least: f32, shown: f32 },
    /// The least width in rem, and its share of the room.
    AtLeast(f32, f32),
}

#[derive(Clone)]
pub(super) struct Columns {
    pub wide: Vec<Option<Wide>>,
    pub is_number: Vec<bool>,
    pub has_ticks: bool,
    pub has_actions: bool,
    pub height: Pixels,
}

/// The room of a column, the same in the head and in the rows.
pub(super) fn cell_of(wide: Wide, is_number: bool) -> Div {
    let cell = div().px_1().min_w_0().h_full().flex().items_center();
    let cell = cell.when(is_number, gpui::Styled::justify_end);
    match wide {
        Wide::Fit { least, shown } => cell
            .flex_grow(0.0)
            .flex_shrink(1.0)
            .flex_basis(rems(shown))
            .min_w(rems(least)),
        Wide::AtLeast(least, share) => {
            let cell = cell.flex_grow(share).flex_shrink(1.0);
            cell.flex_basis(rems(least)).min_w(rems(least))
        }
    }
}

impl Draw<'_, '_> {
    fn columns(&self, table: &ScreenElementTable) -> Columns {
        let room = self.screen.room(&table.id);
        let known = self.view.screen.rows.get(&table.id);
        let known = || known.into_iter().flat_map(|rows| rows.values());
        let wide = table.columns.iter().enumerate().map(|(at, column)| {
            #[expect(clippy::cast_possible_truncation, reason = "a width on the screen")]
            let least = *room.least.get(&column.key)? as f32;
            if !is_fit_column(column) {
                let is_wide = column.width == Some(ScreenColumnWidth::Wide);
                return Some(Wide::AtLeast(least, if is_wide { 3.0 } else { 1.0 }));
            }
            let texts = known().filter(|row| !row.heading);
            let letters = texts.map(|row| cell_text(row, at).units().count());
            let letters = letters.max().unwrap_or_default().min(40);
            #[expect(clippy::cast_precision_loss, reason = "a few letters")]
            let shown = (letters as f32 * LETTER + 1.0).min(MOST_FIT);
            let shown = least.max(shown);
            Some(Wide::Fit { least, shown })
        });
        let mut wide: Vec<_> = wide.collect();
        if !wide
            .iter()
            .flatten()
            .any(|wide| matches!(wide, Wide::AtLeast(..)))
            && let Some(Some(first)) = wide.first_mut()
            && let Wide::Fit { least, .. } = *first
        {
            // One takes what is left, or a table of short columns would leave the end empty.
            *first = Wide::AtLeast(least, 1.0);
        }
        let has_below = room.away.values().any(|away| *away == ColumnAway::Below);
        let is_tall = self
            .view
            .tables
            .get(&table.id)
            .is_some_and(|view| view.is_tall);
        let parts = self.screen.parts(&table.id);
        Columns {
            wide,
            is_number: table
                .columns
                .iter()
                .map(|column| column.kind == Some(ScreenColumnKind::Number))
                .collect(),
            // Rows selected as in a file list show it by their colour.
            has_ticks: parts.ticks && !table.selection,
            has_actions: parts.actions,
            height: if has_below || is_tall {
                TALL
            } else {
                self.theme.sizes.row
            },
        }
    }

    pub(super) fn table(
        &self,
        table: &ScreenElementTable,
        fills: bool,
        primary: Option<&Id>,
    ) -> Div {
        let colors = self.theme.colors;
        let frame = div()
            .flex()
            .flex_col()
            .min_w_0()
            .border_color(colors.border);
        let frame = if fills {
            frame.flex_1().min_h_0().border_t_1()
        } else {
            let frame = frame.rounded(self.theme.sizes.radius_sm).border_1();
            frame.overflow_hidden()
        };
        let empty = table.empty.as_ref().filter(|_| table.row_count == 0);
        if let Some(empty) = empty {
            return frame.child(self.empty(empty, primary));
        }
        let count = i64::try_from(table.row_count).unwrap_or(i64::MAX);
        let columns = Rc::new(self.columns(table));
        let height = columns.height;
        let scroll = self.root.screens.scroll(self.screen.tab(), &table.id);
        let (side, id) = (self.side, table.id.clone());
        let shown = Rc::clone(&columns);
        let rows = uniform_list(
            name(&table.id, "rows"),
            usize::try_from(count).unwrap_or_default(),
            self.cx
                .processor(move |root: &mut Root, range: Range<usize>, window, cx| {
                    let theme = root.theme(window, cx);
                    let Some(draw) = Draw::of(root, side, &theme, cx) else {
                        return Vec::new();
                    };
                    let rows = range.filter_map(|at| i64::try_from(at).ok());
                    rows.map(|at| row(&draw, &id, at, &shown).into_any_element())
                        .collect()
                }),
        );
        let rows = rows.track_scroll(&scroll).size_full();
        #[expect(clippy::cast_precision_loss, reason = "a few rows")]
        let whole = height * count.min(MOST_AMONG_OTHERS) as f32;
        let known = self.screen.shown(&table.id);
        let list = div()
            .id(name(&table.id, ""))
            .role(Role::Grid)
            .aria_label(table.label.to_string_lossy().into_owned())
            .relative()
            .when(fills, |list| list.flex_1().min_h_0())
            .when(!fills, |list| list.h(whole))
            .child(rows)
            .child(rows_shown(
                side,
                &table.id,
                scroll.clone(),
                (height, count),
                known,
                &self.theme,
                self.cx,
            ))
            .child(scrollbar(scroll, &self.theme));
        let problem = self.model.row_problem(self.screen, &table.id);
        let problem = problem.map(|problem| {
            let line = div().flex_none().px_2().py_1();
            let line = line.text_size(self.theme.sizes.meta);
            line.text_color(colors.danger).child(problem)
        });
        frame
            .child(self.head(table, &columns))
            .child(list)
            .children(problem)
    }

    fn head(&self, table: &ScreenElementTable, columns: &Columns) -> Div {
        let Theme { colors, sizes } = self.theme;
        let sort = table.sort.as_ref();
        let titles = table
            .columns
            .iter()
            .zip(&columns.wide)
            .zip(&columns.is_number);
        let titles = titles.filter_map(|((column, wide), is_number)| {
            let sorted = sort.filter(|sort| sort.column == column.key);
            let sign = sorted.map(|sort| if sort.descending { "▼" } else { "▲" });
            let title = column.title.to_string_lossy().into_owned();
            let sort = ScreenAct::Sort {
                table: table.id.clone(),
                column: column.key.clone(),
            };
            let cell = cell_of((*wide)?, *is_number);
            let cell = cell
                .id(name(&table.id, column.key.to_string_lossy()))
                .role(Role::ColumnHeader)
                .aria_label(title.clone())
                .gap_1()
                .when(column.sortable, |cell| {
                    cell.on_click(self.on::<ClickEvent>(sort))
                        .hover(move |style| style.bg(colors.columns_hover_bg))
                })
                .when(sign.is_some(), |cell| {
                    cell.text_color(colors.columns_sort_fg)
                })
                .child(div().min_w_0().truncate().child(title))
                .children(sign);
            Some(cell)
        });
        let titles: Vec<_> = titles.collect();
        div()
            .flex_none()
            .h(HEAD)
            .pl_1()
            .pr_2()
            .flex()
            .items_center()
            .bg(colors.columns_bg)
            .border_b_1()
            .border_color(colors.border)
            .text_size(sizes.meta)
            .text_color(colors.muted_fg)
            .when(columns.has_ticks, |head| head.child(tick_place()))
            .children(titles)
            .when(columns.has_actions, |head| head.child(action_place()))
    }

    fn empty(&self, empty: &ScreenElementTableEmpty, primary: Option<&Id>) -> Div {
        let muted = self.theme.colors.muted_fg;
        let place = column().p_4().items_center().text_center();
        match empty {
            ScreenElementTableEmpty::Text(text) => {
                let text = text.to_string_lossy().into_owned();
                place.text_color(muted).child(text)
            }
            ScreenElementTableEmpty::Title(empty) => {
                let title = div().font_weight(FontWeight::BOLD);
                let title = title.child(empty.title.to_string_lossy().into_owned());
                let text = empty.text.as_ref().map(|text| {
                    let line = div().max_w(rems(44.0)).text_color(muted);
                    line.child(text.to_string_lossy().into_owned())
                });
                let buttons = self.buttons(empty.children.as_deref().unwrap_or_default(), primary);
                place.child(title).children(text).children(buttons)
            }
        }
    }
}

pub(super) fn tick_place() -> Div {
    div()
        .flex_none()
        .w(rems(1.9))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
}

pub(super) fn action_place() -> Div {
    div()
        .flex_none()
        .w(rems(2.2))
        .h_full()
        .flex()
        .items_center()
        .justify_end()
}

/// The sign before a text that is wrong or means something.
pub(super) fn sign_of(
    view: &RowView,
    at: usize,
    theme: &Theme,
) -> Option<(Option<Div>, gpui::Hsla)> {
    let cell = view.cells.get(at)?;
    let tone = if cell.error.is_some() {
        Some(fdash_contracts::ScreenTone::Error)
    } else {
        cell.tone
    };
    let (sign, color) = super::texts::tone_of(tone?, theme);
    let sign = sign.map(|sign| {
        let sign = icon(sign, theme.sizes.inline_icon, color);
        div().flex_none().child(sign)
    });
    Some((sign, color))
}
