//! What outlives a single drawing, and what drawings ask while they are written.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{Value, json};

use super::text;
use crate::screen::limits::ROWS_AT_ONCE;
use crate::screen::session::{KeyNames, Runs};
use crate::screen::table::SortedRows;

/// The rows described before the user interface has said which ones it shows.
const FIRST_ROWS: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sort {
    pub column: String,
    pub descending: bool,
}

impl Sort {
    pub fn tell(&self) -> Value {
        json!({ "column": self.column, "descending": self.descending })
    }
}

#[derive(Default)]
pub(crate) struct Known {
    pub runs: Runs,
    pub names: KeyNames,
    /// What the user closed, as long as the author is not done with it.
    pub closing: HashSet<String>,
    /// A row of a table in which the user pressed a button, though it is not in view any more.
    pub wanted: Option<(String, String)>,
    /// Why the state is not saved, as long as that is so.
    pub problem: Option<String>,
    windows: HashMap<String, (usize, usize)>,
    sorts: HashMap<String, Sort>,
    /// The order of a table's rows, kept from drawing to drawing.
    sorters: HashMap<String, SortedRows>,
}

pub(crate) type KnownCell = Rc<RefCell<Known>>;

impl Known {
    /// The user interface says which rows it shows.
    pub fn shown(&mut self, message: &Value) {
        let number = |name: &str| {
            let number = message.get(name).and_then(Value::as_u64);
            usize::try_from(number.unwrap_or_default()).unwrap_or(usize::MAX)
        };
        let rows = (number("from"), number("count").min(ROWS_AT_ONCE));
        self.windows.insert(text(message, "id").to_owned(), rows);
    }

    pub fn sorted(&mut self, message: &Value) {
        let sort = Sort {
            column: text(message, "column").to_owned(),
            descending: message.get("descending") == Some(&Value::Bool(true)),
        };
        self.sorts.insert(text(message, "id").to_owned(), sort);
    }

    /// From which row on, and how many.
    pub fn window(&self, table: &str) -> (usize, usize) {
        self.windows.get(table).copied().unwrap_or((0, FIRST_ROWS))
    }

    pub fn sort(&self, table: &str) -> Option<Sort> {
        self.sorts.get(table).cloned()
    }

    pub fn sorter(&mut self, table: &str) -> &mut SortedRows {
        self.sorters.entry(table.to_owned()).or_default()
    }

    /// A table that comes back begins at its top again.
    pub fn keep_only(&mut self, is_there: impl Fn(&str) -> bool) {
        self.windows.retain(|id, _| is_there(id));
        self.sorts.retain(|id, _| is_there(id));
        self.sorters.retain(|id, _| is_there(id));
    }
}
