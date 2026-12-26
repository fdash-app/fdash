//! An answer asked for while a page loads, before the page asks.

use fdash_json::Json;

use super::calls::PageAnswer;

/// Used once: by the page's start when it came in time, else by the first call it fits.
#[derive(Debug)]
pub(super) enum Ahead<W> {
    Used,
    /// The call that waits for it, if any.
    Waiting(Option<W>),
    Came(PageAnswer),
}

/// What a call gets from it.
pub(super) enum Taken<W> {
    /// Nothing: the core is to be asked.
    Nothing(W),
    /// The call waits; [`Ahead::came`] gives it back.
    Later,
    Now(W, PageAnswer),
}

impl<W> Ahead<W> {
    /// The answer comes: the call that waited for it, if one did.
    pub fn came(&mut self, answer: PageAnswer) -> Option<(W, PageAnswer)> {
        match std::mem::replace(self, Self::Used) {
            Self::Waiting(Some(waiter)) => Some((waiter, answer)),
            Self::Waiting(None) => {
                *self = Self::Came(answer);
                None
            }
            // Something newer took its place.
            newer => {
                *self = newer;
                None
            }
        }
    }

    /// What came well by now; a failure stays, for the first call to ask again.
    pub fn take_settled(&mut self) -> Option<Json> {
        match std::mem::replace(self, Self::Used) {
            Self::Came(Ok(value)) => Some(value),
            other => {
                *self = other;
                None
            }
        }
    }

    pub fn take(&mut self, waiter: W) -> Taken<W> {
        match std::mem::replace(self, Self::Used) {
            Self::Came(answer) => Taken::Now(waiter, answer),
            Self::Waiting(None) => {
                *self = Self::Waiting(Some(waiter));
                Taken::Later
            }
            other => {
                *self = other;
                Taken::Nothing(waiter)
            }
        }
    }

    /// What was asked is old now; a call that waits already keeps it.
    pub fn forget(&mut self) {
        if !matches!(self, Self::Waiting(Some(_))) {
            *self = Self::Used;
        }
    }
}
