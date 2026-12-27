//! What the hands do with what `table_step` and `row_click` answered.

use std::rc::Rc;

use fdash_contracts::{ScreenElementTable, ScreenRow};
use fdash_json::WireText;

use super::cell_edit::CellEdit;
use super::hands::{Now, TableAround, TableHands};
use super::keys::{AfterEdit, TablePlace, TableStep, after_edit, is_selected};
use crate::described::count;
use crate::session::{UserAction, not_stored};

impl TableHands {
    /// Rows came or went.
    pub fn rows_changed(&mut self, around: &mut TableAround) {
        let now = self.now(around);
        if let Some(at) = self.awaited
            && now.as_ref().is_some_and(|now| now.rows.contains_key(&at))
        {
            self.select_to(around, at);
        }
        let Some(edit) = &mut self.edit else {
            return;
        };
        let place = now
            .as_ref()
            .and_then(|now| edit.place(now.table()?, &now.rows));
        match place {
            Some(index) => edit.index = index,
            // The plugin says that the text was not stored.
            None => self.end_edit(around, AfterEdit::Blur),
        }
    }

    /// A double-click, or a tap; `column`: the one below it.
    pub fn open(&mut self, around: &mut TableAround, at: i64, column: Option<usize>) {
        let Some(now) = self.now(around) else {
            return;
        };
        let Some(row) = now.rows.get(&at) else {
            return;
        };
        let column = column.unwrap_or(self.column);
        let can_edit = self.shape(around, &now, at, 1).is_some_and(|mut shape| {
            shape.cursor.column = column;
            shape.can_edit()
        });
        if can_edit && !(around.room.is_narrow && row.opens) {
            self.begin_edit(around, &now, TablePlace { at, column }, None);
        } else if row.opens {
            self.open_row(around, row);
        } else if let Some(collapsed) = row.collapsed.filter(|_| row.heading) {
            self.fold(around, at, !collapsed);
        }
    }

    /// `is_range`: with every row since the last one, as they were all ticked.
    pub fn tick(&mut self, around: &mut TableAround, at: i64, is_range: bool) {
        let Some(row) = around.view().screen.row(&self.id, at).cloned() else {
            return;
        };
        let begin = self.from.replace(row.key.clone()).filter(|_| is_range);
        let (row_key, to) = match begin {
            Some(begin) => (begin, Some(row.key.clone())),
            None => (row.key.clone(), None),
        };
        around.act(UserAction::Select {
            id: self.id.clone(),
            row: Some(row_key),
            to,
            is_selected: !is_selected(&row),
            is_only: false,
        });
    }

    pub fn fold(&self, around: &mut TableAround, at: i64, is_collapsed: bool) {
        if let Some(row) = around.view().screen.row(&self.id, at) {
            let row = row.key.clone();
            around.act(UserAction::Collapse {
                id: self.id.clone(),
                row,
                is_collapsed,
            });
        }
    }

    /// The user asks for the menu of a row; answers the row it is for, when it has one.
    pub fn menu_at(&mut self, around: &mut TableAround, at: i64) -> Option<Rc<ScreenRow>> {
        let now = self.now(around)?;
        let row = now.rows.get(&at)?;
        let is_for_selected = now.table()?.menu.is_some() && row.selected.is_some();
        if !is_for_selected && row.actions.as_ref().is_none_or(Vec::is_empty) {
            return None;
        }
        // The menu is for the selected rows, so the row it was opened at has to be one of them.
        if is_for_selected && !is_selected(row) {
            self.select_only(around, Some(row));
        }
        let column = self.column;
        self.place(around, TablePlace { at, column });
        Some(Rc::clone(row))
    }

    pub fn type_text(&mut self, value: WireText) {
        if let Some(edit) = &mut self.edit {
            edit.value = value;
        }
    }

    /// The edit of a cell ends; so it does with `Blur` when the table goes away, as what is typed counts.
    pub fn end_edit(&mut self, around: &mut TableAround, how: AfterEdit) {
        let Some(edit) = self.edit.take() else {
            return;
        };
        let now = self.now(around);
        let Some((now, table)) = now.as_ref().and_then(|now| Some((now, now.table()?))) else {
            if how != AfterEdit::Escape && edit.value != edit.before {
                around.tell(not_stored(edit.title, edit.value, None));
            }
            return;
        };
        let cell = edit
            .changed_cell(table)
            .filter(|_| how != AfterEdit::Escape);
        if let Some(cell) = cell
            && let Some(session) = around.session()
        {
            session.edit(cell, edit.value);
        }
        if let Some(shape) = self.shape(around, now, now.at, 1) {
            let place = after_edit(how, &shape);
            self.place(around, place);
        }
    }

    pub(super) fn move_to(&mut self, around: &mut TableAround, to: TablePlace) {
        self.column = to.column;
        if let Some(session) = around.session() {
            session.cursor_to(&self.id, to.at);
        }
    }

    /// Moves, and a range begins here.
    pub(super) fn place(&mut self, around: &mut TableAround, to: TablePlace) {
        let row = around.view().screen.row(&self.id, to.at);
        self.from = row.map(|row| row.key.clone());
        self.awaited = None;
        self.move_to(around, to);
    }

    pub(super) fn select_to(&mut self, around: &mut TableAround, at: i64) {
        let view = around.view();
        let row = view.screen.row(&self.id, at).map(|row| row.key.clone());
        if self.from.is_none() {
            let cursor = view.tables.get(&self.id).map_or(0, |view| view.cursor.at);
            self.from = view.screen.row(&self.id, cursor).map(|row| row.key.clone());
        }
        self.awaited = row.is_none().then_some(at);
        if let (Some(to), Some(from)) = (row, &self.from) {
            self.select(around, from.clone(), Some(to));
        }
    }

    pub(super) fn select_only(&self, around: &mut TableAround, row: Option<&Rc<ScreenRow>>) {
        if let Some(row) = row {
            self.select(around, row.key.clone(), None);
        }
    }

    /// These rows and no others.
    fn select(&self, around: &mut TableAround, row: WireText, to: Option<WireText>) {
        around.act(UserAction::Select {
            id: self.id.clone(),
            row: Some(row),
            to,
            is_selected: true,
            is_only: true,
        });
    }

    fn open_row(&self, around: &mut TableAround, row: &ScreenRow) {
        around.act(UserAction::Open {
            id: self.id.clone(),
            row: row.key.clone(),
        });
    }

    fn begin_edit(
        &mut self,
        around: &TableAround,
        now: &Now,
        to: TablePlace,
        typed: Option<WireText>,
    ) {
        let drafts = &around.view().drafts;
        let row = now.rows.get(&to.at);
        self.edit = now
            .table()
            .zip(row)
            .and_then(|(table, row)| CellEdit::new(table, drafts, row, (to.at, to.column), typed));
    }

    pub(super) fn take(&mut self, around: &mut TableAround, now: &Now, step: TableStep) {
        let row = now.rows.get(&now.at);
        let here = TablePlace {
            at: now.at,
            column: self.column,
        };
        match (step, row, now.table()) {
            (TableStep::Move { to, extends }, _, _) => {
                if extends {
                    self.select_to(around, to.at);
                    self.move_to(around, to);
                } else {
                    self.place(around, to);
                }
                self.cursor_asked += 1;
            }
            (TableStep::Show, _, _) => self.cursor_asked += 1,
            (TableStep::All { is_selected }, _, _) => around.act(UserAction::Select {
                id: self.id.clone(),
                row: None,
                to: None,
                is_selected,
                is_only: false,
            }),
            (TableStep::Open, Some(row), _) => self.open_row(around, row),
            (TableStep::Tick { goes_on, .. }, Some(_), Some(table)) => {
                self.tick(around, here.at, false);
                if goes_on {
                    let at = (here.at + 1).min(count(table.row_count) - 1);
                    self.move_to(around, TablePlace { at, ..here });
                    self.cursor_asked += 1;
                }
            }
            (TableStep::Fold { is_collapsed }, Some(_), _) => {
                self.fold(around, here.at, is_collapsed);
            }
            (TableStep::Edit { text, .. }, Some(_), _) => {
                self.cursor_asked += 1;
                self.begin_edit(around, now, here, text);
            }
            (TableStep::Fill, Some(row), Some(table)) => self.fill(around, row, table),
            _ => {}
        }
    }

    /// The text of the cell under the cursor goes into every selected row.
    fn fill(&self, around: &mut TableAround, row: &ScreenRow, table: &ScreenElementTable) {
        let column = table.columns.get(self.column);
        if let Some((text, column)) = self.copy(around.view()).zip(column) {
            around.act(UserAction::Paste {
                id: self.id.clone(),
                row: row.key.clone(),
                columns: vec![column.key.clone()],
                lines: vec![vec![text]],
                is_for_selected: true,
            });
        }
    }
}
