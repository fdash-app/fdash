//! Tables: rows of the author's own type, of which only those in view are asked for their cells.
mod cells;
mod columns;
mod compare;
mod describe;
mod lines;
mod messages;
mod options;
mod rows;
mod sorted;

pub use cells::{Cell, Shows};
pub use columns::{Column, Columns, ToEdit, ToRead};
pub use compare::SortKey;
pub(crate) use options::rows_of;
pub use options::{Selection, Table};
pub use rows::{Group, Rows, Selected};
pub(crate) use sorted::SortedRows;
