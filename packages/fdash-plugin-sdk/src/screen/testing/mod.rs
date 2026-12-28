//! Opens a screen in a test, without fdash (feature `testing`): what is on it is found by the label or key that the user sees or the author
//! gave. What is not there or is disabled ends the test with a message that says what is.
//!
//! ```ignore
//! let mut screen = open_screen::<Tags>(Options::default().kv("tracks", json!([])));
//! screen.enter("Filter", "abba");
//! screen.press("Write tags");
//! assert_eq!(screen.calls()[0]["name"], "startTask");
//! ```
#![expect(
    clippy::panic,
    reason = "only tests use it, and a panic is how a test fails"
)]
mod files;
pub(crate) mod host;
mod in_table;
mod opened;
mod options;
mod session;
mod shown;
mod texts;
mod viewer_list;

pub use in_table::InTable;
pub use opened::{Opened, open_screen};
pub use options::{Options, Room, file};
#[cfg(test)]
pub(crate) use session::TestSession;
