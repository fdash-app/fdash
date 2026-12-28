//! What outlives a single drawing, and what drawings ask while they are written.
use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;

use super::text;
use crate::screen::by_name::ByName;
use crate::screen::limits::ROWS_AT_ONCE;
use crate::screen::session::{KeyNames, Runs};
use crate::screen::table::SortedRows;
use crate::screen::text_view::ViewNumbers;
use crate::screen::wire::object;

/// The rows described before the user interface has said which ones it shows.
const FIRST_ROWS: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sort {
    pub column: String,
    pub descending: bool,
}

impl Sort {
    pub fn tell(&self) -> Value {
        let says = vec![
            ("column", self.column.as_str().into()),
            ("descending", self.descending.into()),
        ];
        object(says).into()
    }
}

#[derive(Default)]
struct Table {
    /// From which row on the user sees it, and how many.
    window: Option<(usize, usize)>,
    sort: Option<Sort>,
    /// The order of its rows, kept from drawing to drawing.
    rows: SortedRows,
}

#[derive(Default)]
pub(crate) struct Known {
    pub runs: Runs,
    pub names: KeyNames,
    /// What the user closed, as long as the author is not done with it.
    pub closing: Vec<String>,
    /// A row of a table in which the user pressed a button, though it is not in view any more.
    pub wanted: Option<(String, String)>,
    /// Why the state is not saved, as long as that is so.
    pub problem: Option<String>,
    /// A state went to its beginning, as an element cannot show what was kept, or back to that.
    pub has_moved: bool,
    pub views: ViewNumbers,
    tables: ByName<Table>,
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
        self.tables.of(text(message, "id")).window = Some(rows);
    }

    pub fn sorted(&mut self, message: &Value) {
        let sort = Sort {
            column: text(message, "column").to_owned(),
            descending: message.get("descending") == Some(&Value::Bool(true)),
        };
        self.tables.of(text(message, "id")).sort = Some(sort);
    }

    /// From which row on, and how many.
    pub fn window(&self, table: &str) -> (usize, usize) {
        let table = self.tables.get(table);
        let window = table.and_then(|table| table.window);
        window.unwrap_or((0, FIRST_ROWS))
    }

    pub fn sort(&self, table: &str) -> Option<Sort> {
        self.tables.get(table)?.sort.clone()
    }

    pub fn sorter(&mut self, table: &str) -> &mut SortedRows {
        &mut self.tables.of(table).rows
    }

    /// A table that comes back begins at its top again.
    pub fn keep_only(&mut self, is_there: impl Fn(&str) -> bool) {
        self.tables.keep_only(is_there);
    }
}
