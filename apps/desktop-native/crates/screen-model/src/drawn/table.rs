//! What a table shows besides the text of its cells.

use std::rc::Rc;

use fdash_contracts::{ScreenElementTable, ScreenRow, ScreenRowCellsItem};

use super::words::{Say, problem_text};
use crate::arrange::TableParts;
use crate::described::Rows;
use crate::typed::{At, CellPlace, Drafts};

/// What the rows that are known need beside their cells.
pub fn table_parts(table: &ScreenElementTable, rows: Option<&Rc<Rows>>) -> TableParts {
    let known = || rows.into_iter().flat_map(|rows| rows.values());
    let has = |list: Option<usize>| list.is_some_and(|count| count > 0);
    TableParts {
        ticks: known().any(|row| row.selected.is_some()),
        actions: has(table.menu.as_ref().map(Vec::len))
            || known().any(|row| has(row.actions.as_ref().map(Vec::len))),
        pictures: table.pictures.is_some() || known().any(|row| row.picture.is_some()),
    }
}

/// What is wrong in the cells of a row, by the places of their columns.
pub fn problems_of(
    table: &ScreenElementTable,
    row: &ScreenRow,
    drafts: &Drafts,
    say: Say<'_>,
) -> Vec<(usize, String)> {
    let columns = table.columns.iter().enumerate();
    let wrong = columns.filter_map(|(at, column)| {
        let place = At::Cell(CellPlace {
            table: table.id.clone(),
            row: row.key.clone(),
            column: column.key.clone(),
        });
        let typed = drafts.get(&place).and_then(|draft| draft.problem.as_ref());
        let told = match row.cells.get(at) {
            Some(ScreenRowCellsItem::ScreenCell(cell)) => cell.error.as_ref(),
            _ => None,
        };
        let problem = typed
            .map(|problem| problem_text(problem, say))
            .or_else(|| told.map(|told| told.to_string_lossy().into_owned()))?;
        Some((at, problem))
    });
    wrong.collect()
}
