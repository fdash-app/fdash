//! A changed file as its original bytes and numbered steps (ADR-0061, decisions 1, 2 and 9): undo and redo, the pieces
//! of the result and places. Bytes only: no letters, no encodings, no clock, no I/O.

mod changes;
mod digest;
mod edit;
mod history;
mod places;
mod segment;
mod step;
mod table;

pub use changes::Changes;
pub use digest::sha256;
pub use edit::{Edit, Part, Piece};
pub use step::{Step, StepError, StepKind};
