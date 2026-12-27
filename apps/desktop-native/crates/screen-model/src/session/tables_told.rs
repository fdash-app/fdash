//! What the plugin knows of the tables of a screen: where their cursors stand, and which rows are in view.

use std::collections::HashMap;

use fdash_contracts::{CarriedTable, CarriedTableAsked};
use fdash_contracts::{ScreenMessage, ScreenMessageCursor, ScreenMessageRows};
use fdash_json::WireText;

use super::rows_wanted::{FIRST_ROWS, rows_wanted};
use super::screen_session::Told;
use super::table_view::{TableCursor, TableView};
use crate::described::{Id, RowWindow, ScreenDescription, count};
use crate::ordered::Ordered;
use crate::typed::{GoneTo, Latest, RowGoneTo};

#[derive(Debug, Default)]
pub struct TablesTold {
    views: Ordered<Id, TableView>,
    cursors: Latest<Id, WireText>,
    /// Tables whose cursor stands on a row that the plugin does not know of: the row was not known yet, or came under it by
    /// itself.
    ahead: Ordered<Id, ()>,
    /// How many moves of a cursor wait for their turn.
    untold: HashMap<Id, u32>,
    windows: Latest<Id, (i64, i64)>,
    asked: Ordered<Id, RowWindow>,
}

impl TablesTold {
    /// The tables as the window left them that had this session before.
    pub fn from(carried: &[CarriedTable]) -> Self {
        let views = carried.iter().map(|one| {
            let cursor = TableCursor {
                at: one.at,
                row: one.row.clone(),
            };
            let is_tall = one.is_tall;
            (one.id.clone(), TableView { cursor, is_tall })
        });
        let asked = carried.iter().filter_map(|one| {
            let asked = one.asked.as_ref()?;
            let window = RowWindow {
                from: count(asked.from),
                count: count(asked.count),
                n: asked.n,
            };
            Some((one.id.clone(), window))
        });
        Self {
            views: views.collect(),
            asked: asked.collect(),
            ..Self::default()
        }
    }

    /// For the window that goes on with this session.
    pub fn carried(&self) -> Vec<CarriedTable> {
        let tables = self.views.iter().map(|(id, view)| CarriedTable {
            id: id.clone(),
            at: view.cursor.at,
            row: view.cursor.row.clone(),
            is_tall: view.is_tall,
            asked: self.asked.get(id).map(|asked| CarriedTableAsked {
                from: asked.from.unsigned_abs(),
                count: asked.count.unsigned_abs(),
                n: asked.n,
            }),
        });
        tables.collect()
    }

    pub const fn views(&self) -> &Ordered<Id, TableView> {
        &self.views
    }

    /// The rows that were asked for last, by their table.
    pub const fn asked(&self) -> &Ordered<Id, RowWindow> {
        &self.asked
    }

    /// The tables after an update. Answers where the user is now when another row came under a cursor by itself.
    /// `is_later`: other steps wait for their turn, so the plugin hears of a known row by [`TablesTold::tell_move`].
    pub fn updated(
        &mut self,
        before: &ScreenDescription,
        screen: &ScreenDescription,
        answers: u64,
        is_later: bool,
    ) -> Option<GoneTo> {
        let mut views = Ordered::default();
        let mut pushed = None;
        for (id, rows) in screen.rows.iter() {
            let Some(table) = screen.elements.table(id) else {
                continue;
            };
            let is_ahead = self.untold.contains_key(id)
                || self.ahead.contains(id)
                || self.cursors.is_ahead(id, answers);
            let known = self.views.get(id).cloned();
            // Before the first drawing only the window before this one can have known it: it is still the same table.
            let old = if before.version == 0 && known.is_some() {
                Some(table)
            } else {
                before.elements.table(id)
            };
            // A table that comes back begins at its top, for the plugin too.
            if old.is_none() {
                self.forget(id);
            }
            let view = known.filter(|_| old.is_some()).unwrap_or_default();
            let next = view.after(table, old, rows, !is_ahead);
            let row = next.cursor.row.clone();
            views.set(id.clone(), next);
            if table.row_count == 0 {
                self.ahead.remove(id);
            }
            // Its row went and another one came under it: the plugin hears of that one as if the user had gone there.
            let is_pushed = view.cursor.row.is_some() && row != view.cursor.row;
            let is_known = row.as_ref() == table.cursor.as_ref().map(|cursor| &cursor.row);
            if !is_pushed || is_known || !table.follows_cursor {
                continue;
            }
            if is_later && row.is_some() {
                self.will_tell(id);
            } else {
                self.ahead.set(id.clone(), ());
            }
            pushed = Some(gone_to(id, row));
        }
        self.views = views;
        pushed
    }

    /// The same place after the plugin put the cursor elsewhere, which the user sees now.
    pub fn with_cursor_now(&self, gone_to: &mut RowGoneTo) {
        let now = self
            .views
            .get(&gone_to.table)
            .and_then(|view| view.cursor.row.as_ref());
        let (Some(cursor), Some(now)) = (&gone_to.cursor, now) else {
            return;
        };
        if gone_to.row == *cursor {
            gone_to.row = now.clone();
        }
        gone_to.cursor = Some(now.clone());
    }

    /// Says what was kept back until this answer.
    pub fn answered(&mut self, told: &mut Told, screen: &ScreenDescription, answers: u64) {
        for (table, row) in self.cursors.answered(answers) {
            self.tell_cursor(told, screen, &table, Some(row));
        }
        let ahead: Vec<Id> = self.ahead.keys().cloned().collect();
        for table in ahead {
            if !self.untold.contains_key(&table) {
                let view = self.views.get(&table);
                let row = view.and_then(|view| view.cursor.row.clone());
                self.tell_cursor(told, screen, &table, row);
            }
        }
        for (table, wanted) in self.windows.answered(answers) {
            self.ask(told, table, wanted);
        }
    }

    /// Puts the cursor of a table on a row. Answers where the user is then, when it moved.
    pub fn move_to(&mut self, screen: &ScreenDescription, table: &Id, at: i64) -> Option<GoneTo> {
        let mut view = self.views.get(table).cloned().unwrap_or_default();
        let element = screen.elements.table(table);
        let row_count = element.map_or(0, |table| count(table.row_count));
        let row = screen.row(table, at).map(|row| row.key.clone());
        let cursor = TableCursor { at, row };
        if at < 0 || at >= row_count || cursor == view.cursor {
            return None;
        }
        self.will_tell(table);
        let row = cursor.row.clone();
        view.cursor = cursor;
        self.views.set(table.clone(), view);
        Some(gone_to(table, row))
    }

    /// Tells of a move that `move_to` made, once its turn has come.
    pub fn tell_move(
        &mut self,
        told: &mut Told,
        screen: &ScreenDescription,
        table: &Id,
        row: Option<WireText>,
    ) {
        if let Some(untold) = self.untold.get_mut(table) {
            *untold -= 1;
            if *untold == 0 {
                self.untold.remove(table);
            }
        }
        // Another row came under the cursor meanwhile: the plugin hears of that one next.
        let is_pushed = self.ahead.contains(table);
        self.tell_cursor(told, screen, table, row);
        if is_pushed {
            self.ahead.set(table.clone(), ());
        }
    }

    fn tell_cursor(
        &mut self,
        told: &mut Told,
        screen: &ScreenDescription,
        table: &Id,
        row: Option<WireText>,
    ) {
        let element = screen.elements.table(table);
        if !element.is_some_and(|table| table.follows_cursor) {
            return;
        }
        let Some(row) = row else {
            self.ahead.set(table.clone(), ());
            return;
        };
        self.ahead.remove(table);
        let Some(row) = self.cursors.offer(table, row) else {
            return;
        };
        let n = told.say_step(|n| {
            ScreenMessage::Cursor(ScreenMessageCursor {
                n,
                id: table.clone(),
                seen: screen.version,
                row,
            })
        });
        self.cursors.sent(table.clone(), n);
    }

    /// The rows that are in view now, from `first` up to `end`.
    pub fn show(
        &mut self,
        told: &mut Told,
        screen: &ScreenDescription,
        table: &Id,
        (first, end): (i64, i64),
    ) {
        let Some(element) = screen.elements.table(table) else {
            return;
        };
        let asked = self.asked.get(table).copied().unwrap_or(FIRST_ROWS);
        let wanted = rows_wanted((first, end), count(element.row_count), asked);
        if let Some(wanted) = wanted.and_then(|wanted| self.windows.offer(table, wanted)) {
            self.ask(told, table.clone(), wanted);
        }
    }

    /// Whether the plugin still has to follow a cursor.
    pub fn is_moving(&self, answers: u64) -> bool {
        self.views.iter().any(|(id, view)| {
            let is_coming = || self.is_row_coming(id, view.cursor.at, answers);
            self.cursors.is_waiting(id) || (self.ahead.contains(id) && is_coming())
        })
    }

    /// The plugin may describe fewer rows than it said, and then a row never comes.
    fn is_row_coming(&self, table: &Id, at: i64, answers: u64) -> bool {
        let RowWindow { from, count, n } = self.asked.get(table).copied().unwrap_or(FIRST_ROWS);
        at >= 0 && !(n <= answers && at >= from && at < from + count)
    }

    fn will_tell(&mut self, table: &Id) {
        *self.untold.entry(table.clone()).or_default() += 1;
    }

    fn ask(&mut self, told: &mut Told, table: Id, (from, count): (i64, i64)) {
        let n = told.speech.say(|n| {
            ScreenMessage::Rows(ScreenMessageRows {
                n,
                id: table.clone(),
                from: from.unsigned_abs(),
                count: count.unsigned_abs(),
            })
        });
        self.windows.sent(table.clone(), n);
        self.asked.set(table, RowWindow { from, count, n });
    }

    fn forget(&mut self, id: &Id) {
        self.asked.remove(id);
        self.cursors.forget(id);
        self.ahead.remove(id);
        self.windows.forget(id);
    }
}

/// A move to a row, or to one that is not known yet.
fn gone_to(table: &Id, row: Option<WireText>) -> GoneTo {
    row.map_or(GoneTo::Unknown, |row| {
        GoneTo::Row(RowGoneTo {
            table: table.clone(),
            cursor: Some(row.clone()),
            row,
        })
    })
}
