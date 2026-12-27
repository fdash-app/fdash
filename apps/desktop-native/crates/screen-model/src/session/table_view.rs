//! What the renderer knows of a table besides its description. It stays while the tab is hidden.

use std::rc::Rc;

use fdash_contracts::{ScreenElementTable, ScreenRow, ScreenRowCellsItem};
use fdash_json::WireText;

use crate::described::{Rows, count};

/// The place of the cursor, and the row there when it is known; -1 without rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableCursor {
    pub at: i64,
    pub row: Option<WireText>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableView {
    pub cursor: TableCursor,
    /// A cell with a second line or a picture was seen: the rows stay high from then on.
    pub is_tall: bool,
}

impl TableView {
    /// The view after an update. `may_move`: the plugin knows where the user went last, so it may move the cursor.
    pub fn after(
        &self,
        table: &ScreenElementTable,
        before: Option<&ScreenElementTable>,
        rows: &Rows,
        may_move: bool,
    ) -> Self {
        Self {
            cursor: self.cursor.after(table, before, rows, may_move),
            is_tall: self.is_tall || table.pictures.is_some() || rows.values().any(is_tall),
        }
    }
}

impl TableCursor {
    fn after(
        &self,
        table: &ScreenElementTable,
        before: Option<&ScreenElementTable>,
        rows: &Rows,
        may_move: bool,
    ) -> Self {
        if let Some(wanted) = table.cursor.as_ref().filter(|_| may_move) {
            let known = before.and_then(|before| before.cursor.as_ref());
            if known.is_none_or(|known| known.row != wanted.row)
                || self.row.as_ref() == Some(&wanted.row)
            {
                return Self {
                    at: count(wanted.at),
                    row: Some(wanted.row.clone()),
                };
            }
        }
        // The row under the cursor may stand elsewhere now, after a sort or because others came before it.
        let is_it = |row: &Rc<ScreenRow>| self.row.as_ref() == Some(&row.key);
        let moved = if rows.get(&self.at).is_some_and(is_it) {
            None
        } else {
            rows.iter().find(|(_, row)| is_it(row)).map(|(at, _)| *at)
        };
        let row_count = count(table.row_count);
        let least = if row_count == 0 { -1 } else { 0 };
        let at = moved.unwrap_or(self.at).min(row_count - 1).max(least);
        let row = rows.get(&at).map(|row| row.key.clone());
        Self {
            at,
            row: row.or_else(|| self.row.clone().filter(|_| at == self.at)),
        }
    }
}

fn is_tall(row: &Rc<ScreenRow>) -> bool {
    let has_info = |cell: &ScreenRowCellsItem| matches!(cell, ScreenRowCellsItem::ScreenCell(cell) if cell.info.is_some());
    !row.heading && (row.picture.is_some() || row.cells.iter().any(has_info))
}
