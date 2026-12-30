//! The logic of an editable text (ADR-0061, decisions 7 and 9). Who draws it says what the text was after each input; this
//! finds the difference, writes it in the encoding of the file and keeps it as steps in bytes, with undo and redo. Only what was
//! changed is written, so line ends and bytes that no encoding explains stay as they are.
//!
//! Places in the text are units of UTF-16 and every line end is one line feed, as in a text area of a browser.

mod difference;
mod edited_text;
mod encode;
mod groups;
mod letters;
mod line_ends;
mod one_step;
mod places;
mod utf8;
mod written;

pub use edited_text::{EditStep, EditedText, Turned, Typed};
pub use line_ends::LineEnd;
pub use places::Place;
