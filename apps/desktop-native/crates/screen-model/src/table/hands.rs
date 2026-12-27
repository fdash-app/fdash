//! What the user's hands do in one table: where the cursor stands in a row, which rows a range takes, which cell is
//! edited. `table_step` and `row_click` say what a key or a click means, and this does it.

use std::rc::Rc;

use fdash_contracts::{ScreenElement, ScreenElementTable, ScreenRow, ScreenRowSelected};
use fdash_json::WireText;

use super::cell_edit::{CellEdit, CellEditor, text_in_cell};
use super::keys::{Press, TablePlace, TableShape, TableStep, table_step};
use super::selection::{RowClick, lines_of, pasted_cells, row_click};
use crate::arrange::TableRoom;
use crate::described::{Id, Rows, count};
use crate::session::{Notice, ScreenSession, ScreenView, UserAction, paste_cut};

/// The screen the hands work on.
#[derive(Debug)]
pub enum Shown<'a> {
    Open(&'a mut ScreenSession),
    /// The last drawing, while the plugin hears nothing.
    Still(&'a ScreenView),
}

#[derive(Debug)]
pub struct TableAround<'a> {
    pub shown: Shown<'a>,
    /// Nothing is edited in a column that is away; the details are for that.
    pub room: &'a TableRoom,
    /// A mouse, not a finger.
    pub is_fine: bool,
}

impl TableAround<'_> {
    pub(super) const fn view(&self) -> &ScreenView {
        match &self.shown {
            Shown::Open(session) => session.view(),
            Shown::Still(view) => view,
        }
    }

    pub(super) const fn session(&mut self) -> Option<&mut ScreenSession> {
        match &mut self.shown {
            Shown::Open(session) => Some(session),
            Shown::Still(_) => None,
        }
    }

    pub(super) fn act(&mut self, action: UserAction) {
        if let Some(session) = self.session() {
            session.act(action);
        }
    }

    pub(super) fn tell(&mut self, news: Notice) {
        if let Some(session) = self.session() {
            session.tell(news);
        }
    }
}

/// What a key led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTaken {
    /// The table took it.
    Mine,
    /// The menu of this row opens.
    Menu(i64),
    /// A field appeared that hears the rest of this key, so it must not be stopped.
    Composes,
    /// A copy or a paste follows.
    Clipboard,
}

/// A table as it is now, on its own while the session changes.
pub(super) struct Now {
    element: Rc<ScreenElement>,
    pub rows: Rc<Rows>,
    pub at: i64,
}

impl Now {
    /// `None` when it is gone.
    pub fn table(&self) -> Option<&ScreenElementTable> {
        match self.element.as_ref() {
            ScreenElement::Table(table) => Some(table),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TableHands {
    pub(super) id: Id,
    pub(super) column: usize,
    pub(super) cursor_asked: u64,
    /// The row a range begins at: where the cursor was placed or a row was selected last.
    pub(super) from: Option<WireText>,
    /// A range up to a row that is not known yet; it is selected once the row comes.
    pub(super) awaited: Option<i64>,
    pub(super) edit: Option<CellEdit>,
}

impl TableHands {
    pub const fn new(id: Id) -> Self {
        Self {
            id,
            column: 0,
            cursor_asked: 0,
            from: None,
            awaited: None,
            edit: None,
        }
    }

    /// The place of the row under the cursor, and the column where it moves from cell to cell.
    pub fn cursor(&self, view: &ScreenView) -> (i64, Option<usize>) {
        let at = view.tables.get(&self.id).map_or(0, |view| view.cursor.at);
        let table = view.screen.elements.table(&self.id);
        let is_on_cell = table.is_some_and(|table| table.columns.iter().any(|one| one.editable));
        (at, is_on_cell.then_some(self.column))
    }

    /// How often a key asked for the cursor, also where it stays (Home on the first row, a cell that is edited, a menu):
    /// the renderer shows it then.
    pub const fn cursor_asked(&self) -> u64 {
        self.cursor_asked
    }

    pub fn editor(&self, view: &ScreenView) -> Option<CellEditor> {
        let edit = self.edit.clone()?;
        let table = view.screen.elements.table(&self.id)?;
        table.columns.get(edit.column)?;
        let rows = view.screen.rows.get(&self.id).cloned().unwrap_or_default();
        Some(CellEditor {
            problem: edit.problem(table),
            edit: CellEdit {
                index: edit.place(table, &rows).unwrap_or(edit.index),
                ..edit
            },
        })
    }

    /// What the key did; `None`: it is for others.
    pub fn key(
        &mut self,
        around: &mut TableAround,
        press: &Press,
        page_rows: i64,
    ) -> Option<KeyTaken> {
        let now = self.now(around)?;
        let step = table_step(press, &self.shape(around, &now, now.at, page_rows)?)?;
        Some(match step {
            TableStep::Clipboard => KeyTaken::Clipboard,
            TableStep::Menu => {
                self.cursor_asked += 1;
                KeyTaken::Menu(now.at)
            }
            TableStep::Edit { composes: true, .. } => {
                self.take(around, &now, step);
                KeyTaken::Composes
            }
            _ => {
                self.take(around, &now, step);
                KeyTaken::Mine
            }
        })
    }

    /// A click on a row, or a tap; `column`: the one below it.
    pub fn press(
        &mut self,
        around: &mut TableAround,
        at: i64,
        column: Option<usize>,
        (ctrl, shift): (bool, bool),
    ) {
        let Some(now) = self.now(around) else {
            return;
        };
        let column = column.unwrap_or(self.column);
        let row = now.rows.get(&at);
        let is_selected = now.table().is_some_and(|table| table.selection)
            && row.is_some_and(|row| row.selected.is_some());
        let click = row_click(around.is_fine, ctrl, shift);
        match click {
            RowClick::Range if is_selected => {
                self.select_to(around, at);
                self.move_to(around, TablePlace { at, column });
                return;
            }
            RowClick::Toggle if is_selected => self.tick(around, at, false),
            RowClick::Only if is_selected => self.select_only(around, row),
            _ => {}
        }
        self.place(around, TablePlace { at, column });
    }

    /// The text of the cell under the cursor.
    pub fn copy(&self, view: &ScreenView) -> Option<WireText> {
        let table = view.screen.elements.table(&self.id)?;
        let at = view.tables.get(&self.id).map_or(0, |view| view.cursor.at);
        let row = view.screen.row(&self.id, at)?;
        table.columns.get(self.column)?;
        (!row.heading).then(|| text_in_cell(table, &view.drafts, row, self.column))
    }

    pub fn paste(&mut self, around: &mut TableAround, text: &str) {
        let Some(now) = self.now(around) else {
            return;
        };
        let row = now.rows.get(&now.at);
        let paste = now.table().zip(row).and_then(|(table, row)| {
            pasted_cells(&self.id, text, row, &table.columns, self.column)
        });
        let Some(paste) = paste else {
            return;
        };
        let taken = match &paste {
            UserAction::Paste { lines, .. } => lines.len(),
            _ => 0,
        };
        around.act(paste);
        let lines = lines_of(text).len();
        if taken < lines {
            around.tell(paste_cut(taken as u64, lines as u64));
        }
    }

    pub(super) fn now(&self, around: &TableAround) -> Option<Now> {
        let view = around.view();
        let element = view.screen.elements.by_id.get(&self.id)?;
        matches!(element.as_ref(), ScreenElement::Table(_)).then(|| Now {
            element: Rc::clone(element),
            rows: view.screen.rows.get(&self.id).cloned().unwrap_or_default(),
            at: view.tables.get(&self.id).map_or(0, |view| view.cursor.at),
        })
    }

    pub(super) fn shape<'a>(
        &self,
        around: &TableAround,
        now: &'a Now,
        at: i64,
        page_rows: i64,
    ) -> Option<TableShape<'a>> {
        let table = now.table()?;
        let is_there = |key| !around.room.away.contains_key(key);
        let columns = table.columns.iter();
        let is_selected = |row: &Rc<ScreenRow>| {
            let selected = row.selected.as_ref();
            selected.is_some_and(|one| *one != ScreenRowSelected::Bool(false))
        };
        Some(TableShape {
            row_count: count(table.row_count),
            columns: columns
                .map(|one| one.editable && is_there(&one.key))
                .collect(),
            page_rows,
            cursor: TablePlace {
                at,
                column: self.column,
            },
            row: now.rows.get(&at).map(Rc::as_ref),
            selects_rows: table.selection,
            has_selected: now.rows.values().any(is_selected),
        })
    }
}
