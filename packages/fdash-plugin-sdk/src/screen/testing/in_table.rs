//! What the user does in a table of an opened screen.
use serde_json::{Value, json};

use super::opened::Opened;
use super::shown::list;
use super::texts::{listed, name_of};
use crate::screen::definition::Screen;
use crate::screen::drawing::text;

/// A table of a screen in a test. Rows are named by their key.
pub struct InTable<'a, S: Screen> {
    pub(super) screen: &'a mut Opened<S>,
    pub(super) label: String,
}

impl<S: Screen> InTable<'_, S> {
    #[track_caller]
    fn table(&self) -> Value {
        self.screen.element("table", &self.label)
    }

    /// The rows as `ScreenRow` of the contracts, up to 400, headings among them.
    #[track_caller]
    pub fn rows(&self) -> Vec<Value> {
        let table = self.table();
        self.screen
            .shown
            .rows_in(&table)
            .into_iter()
            .cloned()
            .collect()
    }

    #[track_caller]
    pub fn row(&self, key: impl ToString) -> Value {
        let (key, rows) = (key.to_string(), self.rows());
        let found = rows.iter().find(|row| text(row, "key") == key);
        let Some(found) = found else {
            let there = listed(rows.iter().map(|row| text(row, "key")));
            panic!("The table '{}' has no row '{key}', but {there}", self.label)
        };
        found.clone()
    }

    /// The text of a cell, by the title of its column.
    #[track_caller]
    pub fn cell(&self, key: impl ToString, column: &str) -> String {
        let cell = self.at(&self.row(key), column).1;
        cell.as_str()
            .unwrap_or_else(|| text(&cell, "text"))
            .to_owned()
    }

    /// The column with this title, and the cell of the row in it.
    #[track_caller]
    fn at(&self, row: &Value, title: &str) -> (Value, Value) {
        let table = self.table();
        let columns: Vec<_> = list(&table, "columns").collect();
        let at = columns.iter().position(|one| name_of(one) == title);
        let found = at.and_then(|at| Some((*columns.get(at)?, list(row, "cells").nth(at)?)));
        let Some((column, cell)) = found else {
            let there = listed(columns.iter().map(|one| name_of(one)));
            panic!(
                "The table '{}' has no column '{title}', but {there}",
                self.label
            )
        };
        (column.clone(), cell.clone())
    }

    /// What the user does with a row.
    #[track_caller]
    fn say(&mut self, kind: &str, key: impl ToString, more: Value) {
        let (table, row) = (self.table(), self.row(key));
        let mut message = json!({ "type": kind, "id": table.get("id"), "row": row.get("key") });
        if let (Some(message), Value::Object(more)) = (message.as_object_mut(), more) {
            message.extend(more);
        }
        self.screen.say(message);
    }

    /// Presses a button of a row; a question before it is answered with yes.
    #[track_caller]
    pub fn press(&mut self, key: impl ToString, label: &str) {
        let key = key.to_string();
        let row = self.row(&key);
        let mut actions = list(&row, "actions");
        let Some(action) = actions.find(|one| text(one, "label") == label) else {
            let there = listed(list(&row, "actions").map(|one| text(one, "label")));
            panic!("The row '{key}' has no button '{label}', but {there}");
        };
        if action.get("disabled").is_some() {
            panic!("The button '{label}' of the row '{key}' is disabled");
        }
        self.say("press", key, json!({ "action": action.get("id") }));
    }

    /// Types into a cell.
    #[track_caller]
    pub fn edit(&mut self, key: impl ToString, column: &str, typed: &str) {
        let key = key.to_string();
        let (at, cell) = self.at(&self.row(&key), column);
        if at.get("editable").is_none() || cell.get("readOnly").is_some() {
            panic!("The cell '{column}' of the row '{key}' cannot be edited");
        }
        self.say(
            "edit",
            key,
            json!({ "column": at.get("key"), "value": typed }),
        );
    }

    /// Enter on a row.
    #[track_caller]
    pub fn open(&mut self, key: impl ToString) {
        let key = key.to_string();
        if self.row(&key).get("opens").is_none() {
            panic!("The row '{key}' does not open");
        }
        self.say("open", key, Value::Null);
    }

    /// Moves the cursor to a row.
    #[track_caller]
    pub fn cursor(&mut self, key: impl ToString) {
        self.say("cursor", key, Value::Null);
    }

    #[track_caller]
    pub fn select(&mut self, key: impl ToString, is_selected: bool) {
        self.say("select", key, json!({ "selected": is_selected }));
    }

    /// Selects all rows from one to another.
    #[track_caller]
    pub fn select_to(&mut self, key: impl ToString, last: impl ToString) {
        let last = self.row(last);
        self.say(
            "select",
            key,
            json!({ "to": last.get("key"), "selected": true }),
        );
    }

    #[track_caller]
    pub fn collapse(&mut self, key: impl ToString, is_collapsed: bool) {
        self.say("collapse", key, json!({ "collapsed": is_collapsed }));
    }
}
