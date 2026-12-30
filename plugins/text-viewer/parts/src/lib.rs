//! What the screens of the text viewer and the text editor have in common.
mod rows;
pub mod words;

pub use rows::{Outcome, Row, find_row, found, line_row};
