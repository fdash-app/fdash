//! What a key does in a table, the same with every renderer.

use fdash_contracts::{ScreenRow, ScreenRowCellsItem, ScreenRowSelected};
use fdash_json::WireText;

/// A key as a browser names it (`ArrowDown`, `Enter`, `a`), with Ctrl (or Command on macOS) and Shift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
}

impl Press {
    /// It types one letter.
    fn is_letter(&self) -> bool {
        self.key.encode_utf16().count() == 1
    }
}

/// A row and the place of the column, where the cursor moves from cell to cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TablePlace {
    pub at: i64,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct TableShape<'a> {
    pub row_count: i64,
    /// Of each column whether it can be edited.
    pub columns: Vec<bool>,
    pub page_rows: i64,
    pub cursor: TablePlace,
    /// The row under the cursor, when it is known.
    pub row: Option<&'a ScreenRow>,
    /// Rows are selected as in a file list (`table.selection`).
    pub selects_rows: bool,
    /// Some row that is known is selected.
    pub has_selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableStep {
    /// `extends`: the rows from where the cursor was placed last up to there are selected, and only they.
    Move {
        to: TablePlace,
        extends: bool,
    },
    Open,
    /// `goes_on`: the cursor goes down after it.
    Tick {
        is_selected: bool,
        goes_on: bool,
    },
    All {
        is_selected: bool,
    },
    /// The value of the cell goes into every selected row.
    Fill,
    /// The renderer hears of it as a copy or a paste; nobody else should.
    Clipboard,
    Fold {
        is_collapsed: bool,
    },
    /// `text`: what was typed, which takes the place of the old value. `composes`: the key begins a letter that takes
    /// several keys; the field has to have the focus before the next one, and takes the place of the old value.
    Edit {
        text: Option<WireText>,
        composes: bool,
    },
    Menu,
    /// The row that the key is for is far away and not known: it comes into view, and the next press acts.
    Show,
}

impl TableShape<'_> {
    /// A table with a column that can be edited is worked in like a spreadsheet: the cursor stands on a cell.
    pub fn has_cell_cursor(&self) -> bool {
        self.columns.contains(&true)
    }

    pub fn can_edit(&self) -> bool {
        let is_editable = self.columns.get(self.cursor.column) == Some(&true);
        self.row.is_some_and(|row| {
            let cell = row.cells.get(self.cursor.column);
            let is_fixed =
                matches!(cell, Some(ScreenRowCellsItem::ScreenCell(cell)) if cell.read_only);
            !row.heading && is_editable && !is_fixed
        })
    }

    fn within(&self, at: i64) -> i64 {
        at.min(self.row_count - 1).max(0)
    }
}

pub fn is_selected(row: &ScreenRow) -> bool {
    row.selected == Some(ScreenRowSelected::Bool(true))
}

/// What the key does; `None`: nothing, it is for others.
///
/// Enter edits a cell that can be edited and opens the row elsewhere. Left and Right fold a row where the cursor stands on
/// whole rows, or on a heading. Where rows are selected as in a file list, Shift with a key that moves up or down selects.
pub fn table_step(press: &Press, shape: &TableShape) -> Option<TableStep> {
    let Press { ctrl, shift, .. } = *press;
    let TablePlace { at, column } = shape.cursor;
    let row = shape.row;
    if row.is_none() && shape.row_count > 0 && is_for_row(press, shape) {
        return Some(TableStep::Show);
    }
    let is_on_cell = shape.has_cell_cursor() && !row.is_some_and(|row| row.heading);
    let last_column = shape.columns.len().saturating_sub(1);
    let to = |to: i64, column: usize| {
        (shape.row_count > 0).then(|| TableStep::Move {
            to: TablePlace {
                at: shape.within(to),
                column: column.min(last_column),
            },
            extends: shift && shape.selects_rows && to != at,
        })
    };
    let edit = |text: Option<&str>, composes| {
        shape.can_edit().then(|| TableStep::Edit {
            text: text.map(WireText::from),
            composes,
        })
    };
    let tick = |goes_on| {
        let row = row.filter(|row| row.selected.is_some())?;
        let is_selected = !is_selected(row);
        Some(TableStep::Tick {
            is_selected,
            goes_on,
        })
    };
    match press.key.as_str() {
        "ArrowUp" => to(at - 1, column),
        "ArrowDown" => to(at + 1, column),
        "PageUp" => to(at - shape.page_rows, column),
        "PageDown" => to(at + shape.page_rows, column),
        "Home" if is_on_cell && !ctrl => to(at, 0),
        "Home" => to(0, column),
        "End" if is_on_cell && !ctrl => to(at, last_column),
        "End" => to(shape.row_count - 1, column),
        "ArrowLeft" if is_on_cell => to(at, column.saturating_sub(1)),
        "ArrowRight" if is_on_cell => to(at, column + 1),
        "ArrowLeft" => fold(row, true),
        "ArrowRight" => fold(row, false),
        // With Ctrl it presses the main button of the screen (`shortcut_of`).
        "Enter" if ctrl => None,
        "Enter" => edit(None, false).or_else(|| row?.opens.then_some(TableStep::Open)),
        "F2" => edit(None, false),
        "Delete" | "Backspace" => edit(Some(""), false),
        " " => tick(false),
        "Insert" if !ctrl && !shift => tick(true),
        "Escape" if shape.selects_rows && shape.has_selected => {
            Some(TableStep::All { is_selected: false })
        }
        "ContextMenu" => Some(TableStep::Menu),
        "F10" if shift => Some(TableStep::Menu),
        // An accent, or an input method for Chinese, Japanese or Korean.
        "Dead" | "Process" => edit(None, true),
        key if ctrl => with_ctrl(&key.to_lowercase(), shape),
        key if press.is_letter() => edit(Some(key), false),
        _ => None,
    }
}

/// Whether a key does something to the row under the cursor, which only the row itself can tell.
fn is_for_row(press: &Press, shape: &TableShape) -> bool {
    let edits = ["F2", "Delete", "Backspace", "Dead", "Process"];
    match press.key.as_str() {
        _ if press.ctrl => false,
        "Enter" | " " => true,
        "Insert" => !press.shift,
        key => (press.is_letter() || edits.contains(&key)) && shape.has_cell_cursor(),
    }
}

fn with_ctrl(key: &str, shape: &TableShape) -> Option<TableStep> {
    match key {
        "a" => Some(TableStep::All { is_selected: true }),
        "d" if shape.selects_rows && shape.can_edit() => Some(TableStep::Fill),
        "c" | "v" if shape.has_cell_cursor() => Some(TableStep::Clipboard),
        _ => None,
    }
}

fn fold(row: Option<&ScreenRow>, is_collapsed: bool) -> Option<TableStep> {
    let was = row?.collapsed?;
    (was != is_collapsed).then_some(TableStep::Fold { is_collapsed })
}

/// How the edit of a cell ended. `Blur`: the focus went elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterEdit {
    Enter,
    Tab,
    BackTab,
    Escape,
    Blur,
}

/// Where the cursor goes then: down after Enter, to the next cell that can be edited after Tab.
pub fn after_edit(how: AfterEdit, shape: &TableShape) -> TablePlace {
    let cursor = shape.cursor;
    let step = match how {
        AfterEdit::Enter => {
            let at = shape.within(cursor.at + 1);
            return TablePlace { at, ..cursor };
        }
        AfterEdit::Tab => 1,
        AfterEdit::BackTab => -1,
        AfterEdit::Escape | AfterEdit::Blur => return cursor,
    };
    let columns = shape.columns.iter().enumerate();
    let own: Vec<usize> = columns
        .filter_map(|(at, is_editable)| is_editable.then_some(at))
        .collect();
    let next = match (how, own.iter().position(|at| *at == cursor.column)) {
        (AfterEdit::Tab, here) => own.get(here.map_or(0, |here| here + 1)),
        (_, here) => here.and_then(|here| own.get(here.checked_sub(1)?)),
    };
    if let Some(column) = next {
        return TablePlace {
            column: *column,
            ..cursor
        };
    }
    let at = cursor.at + step;
    if at < 0 || at >= shape.row_count {
        return cursor;
    }
    let first = if how == AfterEdit::Tab {
        own.first()
    } else {
        own.last()
    };
    TablePlace {
        at,
        column: first.copied().unwrap_or(cursor.column),
    }
}
