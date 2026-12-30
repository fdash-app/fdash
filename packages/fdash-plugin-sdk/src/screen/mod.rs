//! Screens that fdash draws from a description (manifest `contributes.screens`, ADR-0050, ADR-0060): a type that implements [`Screen`]
//! holds the state, answers what the screen shows now, and has a method for each thing the user can do. The README has an example.
mod by_name;
mod context;
mod definition;
mod drawing;
mod erased;
mod error;
mod file;
mod host;
mod kept_json;
mod limits;
mod open_file;
mod placed;
mod run;
mod session;
mod state;
mod table;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;
mod text_edit;
mod text_view;
mod ui;
mod viewer;
mod wire;
mod work;

pub use context::{Cx, Kv, Timer};
pub use definition::{Screen, Shortcut, Shortcuts};
pub use error::{Error, Result};
pub use file::{File, FileKind, FilePath};
pub use open_file::{FileStream, OpenScreenFile};
pub use run::run;
pub use session::{About, Job, PlanState, Progress, Task, TaskStatus};
pub use state::State;
pub use table::*;
pub use text_edit::{AnyTextView, EditState, LineEnd, TextEdit, text_edit};
pub use text_view::{
    KeyAct, LineAct, ShownFile, TextAct, TextCounting, TextLine, TextSearch, TextSet, TextView,
    text_view,
};
pub use ui::*;
pub use viewer::{Around, Neighbour, Viewer};
pub use work::{Handled, Work};
