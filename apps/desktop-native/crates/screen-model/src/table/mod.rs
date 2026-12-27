//! What the user's hands do in a table.

mod cell_edit;
mod hands;
mod hands_acts;
mod keys;
mod selection;

pub use cell_edit::CellEditor;
pub use hands::{KeyTaken, Shown, TableAround, TableHands};
pub use keys::{AfterEdit, Press, TablePlace, TableShape, TableStep, after_edit, table_step};
pub use selection::{RowClick, pasted_cells, row_click};
