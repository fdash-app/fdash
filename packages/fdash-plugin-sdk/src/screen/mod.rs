//! Screens that fdash draws from a description (manifest `contributes.screens`, ADR-0050, ADR-0060): a type that implements [`Screen`]
//! holds the state, answers what the screen shows now, and has a method for each thing the user can do. The README has an example.
mod context;
mod definition;
mod drawing;
mod error;
mod file;
mod host;
mod limits;
mod run;
mod session;
mod state;
mod table;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;
mod ui;
mod work;

pub use context::{Cx, Kv, Timer};
pub use definition::{Screen, Shortcuts};
pub use error::{Error, Result};
pub use file::{File, FileKind, FilePath};
pub use run::run;
pub use session::{About, Job, PlanState, Progress, Task, TaskStatus};
pub use state::State;
pub use table::*;
pub use ui::*;
pub use work::{Handled, Work};
