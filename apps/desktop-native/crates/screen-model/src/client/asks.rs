//! What a screen that is kept open wants of the world outside, and what it is told.

use fdash_contracts::{ErrorBody, ScreenCall};

use crate::session::Notice;

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Also while the plugin comes back; the last drawing is shown until then.
    Opening,
    Open,
    Ended(ErrorBody),
}

/// What the client wants of the world outside.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenAsk {
    /// [`super::ScreenClient::opened`] takes the answer.
    Open {
        session: String,
    },
    /// [`super::ScreenClient::sent`] takes the answer.
    Send {
        session: String,
        messages: Vec<fdash_contracts::ScreenMessage>,
    },
    Close {
        session: String,
    },
    /// [`super::ScreenClient::answered`] takes the answer.
    Call {
        session: String,
        call: ScreenCall,
    },
    /// For the user, as the tab is closed.
    Tell(Notice),
}

/// Why a session was not opened.
#[derive(Debug, Clone, PartialEq)]
pub enum NotOpened {
    Unreached,
    Refused(ErrorBody),
}
