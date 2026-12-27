//! What a click on a row does, and what is pasted into cells.

use fdash_contracts::{ScreenColumn, ScreenRow};
use fdash_json::WireText;

use super::keys::is_selected;
use crate::described::Id;
use crate::limits;
use crate::session::UserAction;

/// What a click on a row does besides moving the cursor there. `Only`: the row, or the group of a heading, and nothing
/// else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowClick {
    Nothing,
    Only,
    Toggle,
    Range,
}

/// A table whose rows are selected as in a file list. The selection says what the form beside it changes, and a row
/// forgotten from before would be changed too, so a plain click always begins anew; the device setting "Mouse selection" is
/// for files. A tap (`is_fine` is false) opens a row and leaves what was ticked.
pub const fn row_click(is_fine: bool, ctrl: bool, shift: bool) -> RowClick {
    match (shift, ctrl, is_fine) {
        (true, _, _) => RowClick::Range,
        (_, true, _) => RowClick::Toggle,
        (_, _, true) => RowClick::Only,
        _ => RowClick::Nothing,
    }
}

/// A text from the clipboard as values for cells, as spreadsheets write it: a line for each row, a tab between columns.
/// They go into the cells from the cursor on, to the right and down. One line on a selected row goes into every selected
/// row.
pub fn pasted_cells(
    table: &Id,
    text: &str,
    row: &ScreenRow,
    columns: &[ScreenColumn],
    column: usize,
) -> Option<UserAction> {
    let columns = columns.get(column..).unwrap_or_default();
    let cell = |value: &str| {
        let units: Vec<u16> = value.encode_utf16().take(limits::LABEL).collect();
        WireText::from_utf16(&units)
    };
    let line = |line: &str| line.split('\t').take(columns.len()).map(cell).collect();
    let lines = lines_of(text).into_iter().take(limits::PASTED_ROWS);
    let lines: Vec<Vec<WireText>> = lines.map(line).collect();
    let width = lines.iter().map(Vec::len).max().unwrap_or_default();
    if text.is_empty() || width == 0 {
        return None;
    }
    Some(UserAction::Paste {
        id: table.clone(),
        row: row.key.clone(),
        columns: columns
            .iter()
            .take(width)
            .map(|one| one.key.clone())
            .collect(),
        is_for_selected: lines.len() == 1 && is_selected(row),
        lines,
    })
}

/// How many lines a text from the clipboard has: more than a paste takes are left out, and the user has to hear of it.
pub fn lines_of(text: &str) -> Vec<&str> {
    let text = text.strip_suffix('\n').map_or(text, without_return);
    let lines = text.split('\n').collect::<Vec<_>>();
    let last = lines.len() - 1;
    let lines = lines.into_iter().enumerate();
    lines
        .map(|(at, line)| {
            if at < last {
                without_return(line)
            } else {
                line
            }
        })
        .collect()
}

fn without_return(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}
