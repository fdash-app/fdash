//! A cell that is edited now: the plugin hears of the text when the edit ends, and of nothing when it is given up.

use fdash_contracts::{ScreenElementTable, ScreenRow};
use fdash_json::WireText;

use crate::described::{Rows, cell_text, count};
use crate::limits;
use crate::typed::{At, CellPlace, DraftProblem, Drafts, text_problem, text_value};

#[derive(Debug, Clone, PartialEq)]
pub struct CellEdit {
    pub row: WireText,
    pub column: usize,
    /// The title of the column.
    pub title: WireText,
    pub before: WireText,
    pub value: WireText,
    /// The whole text is chosen when the edit begins, so the next letter takes its place.
    pub selects_all: bool,
    /// Where the row stood last.
    pub index: i64,
}

/// What a renderer draws over the cell.
#[derive(Debug, Clone, PartialEq)]
pub struct CellEditor {
    pub edit: CellEdit,
    pub problem: Option<DraftProblem>,
}

impl CellEdit {
    /// `typed` takes the place of the text of the cell.
    pub fn new(
        table: &ScreenElementTable,
        drafts: &Drafts,
        row: &ScreenRow,
        (index, column): (i64, usize),
        typed: Option<WireText>,
    ) -> Option<Self> {
        let before = text_in_cell(table, drafts, row, column);
        Some(Self {
            row: row.key.clone(),
            column,
            title: table.columns.get(column)?.title.clone(),
            selects_all: typed.is_none(),
            value: typed.unwrap_or_else(|| before.clone()),
            before,
            index,
        })
    }

    /// Where the row stands now, as others may have come before it. A row nobody knows is out of the rows that were asked
    /// for, or gone (`None`) when another one stands in its place.
    pub fn place(&self, table: &ScreenElementTable, rows: &Rows) -> Option<i64> {
        let there = rows.get(&self.index);
        if there.is_some_and(|row| row.key == self.row) {
            return Some(self.index);
        }
        let found = rows.iter().find(|(_, row)| row.key == self.row);
        let is_out_of_view = there.is_none() && self.index < count(table.row_count);
        found
            .map(|(at, _)| *at)
            .or_else(|| is_out_of_view.then_some(self.index))
    }

    pub fn problem(&self, table: &ScreenElementTable) -> Option<DraftProblem> {
        text_problem(table.columns.get(self.column)?, &self.value, limits::LABEL)
    }

    /// The cell, when its text is another one than before.
    pub fn changed_cell(&self, table: &ScreenElementTable) -> Option<CellPlace> {
        let column = table.columns.get(self.column)?;
        (self.value != self.before).then(|| CellPlace {
            table: table.id.clone(),
            row: self.row.clone(),
            column: column.key.clone(),
        })
    }
}

/// What a cell shows: what the user typed until the plugin has answered it, else the plugin's text.
pub fn text_in_cell(
    table: &ScreenElementTable,
    drafts: &Drafts,
    row: &ScreenRow,
    column: usize,
) -> WireText {
    let draft = table.columns.get(column).and_then(|column| {
        drafts.get(&At::Cell(CellPlace {
            table: table.id.clone(),
            row: row.key.clone(),
            column: column.key.clone(),
        }))
    });
    draft.map_or_else(|| cell_text(row, column), |draft| text_value(&draft.value))
}
