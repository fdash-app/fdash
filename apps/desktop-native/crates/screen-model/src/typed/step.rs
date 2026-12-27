//! A step of the user besides typing.

use fdash_json::WireText;

use super::unstored::EnteredField;
use crate::described::Id;
use crate::session::{ClosedPart, UserAction};

/// Something the user did that the plugin hears of when its turn comes.
#[derive(Debug, Clone)]
pub enum Step {
    Act {
        action: Box<UserAction>,
        seen: u64,
        entered: Option<EnteredField>,
        /// What `Pastes` knows it by.
        paste: Option<u64>,
        closes: Option<ClosedPart>,
    },
    /// The cursor of a table went to a row.
    Move { table: Id, row: Option<WireText> },
}

impl Step {
    /// It is meant for the record too.
    pub const fn is_for_record(&self) -> bool {
        matches!(
            self,
            Self::Act {
                entered: Some(_),
                ..
            }
        )
    }
}
