//! What is looked for, and when it is searched.

use super::long::Long;
use crate::reader::Query;

/// How long after the last letter a small file is searched; a large one waits until a match is asked for.
const TYPED_MS: u64 = 200;

#[derive(Debug, Default)]
pub(crate) struct FindBar {
    pub text: String,
    pub match_case: bool,
    typed: Option<u64>,
    long: Long,
}

impl FindBar {
    pub(crate) fn edited(&mut self, text: &str) {
        self.text = Query::cut(text);
    }

    /// What was just typed is searched a little later in a small file.
    pub(crate) fn wait(&mut self, is_small: bool, now: u64) {
        self.typed = is_small.then_some(now + TYPED_MS);
    }

    /// What is looked for now: nothing is waited for any more.
    pub(crate) fn take_query(&mut self) -> Query {
        self.typed = None;
        Query {
            text: self.text.clone(),
            match_case: self.match_case,
        }
    }

    /// Whether what was typed is to be searched now.
    pub(crate) fn is_due(&mut self, now: u64) -> bool {
        self.typed.take_if(|due| *due <= now).is_some()
    }

    /// Whether what was typed is searched a little later.
    pub(crate) fn is_waiting(&self) -> bool {
        self.typed.is_some()
    }

    /// To be called after everything that may start or end a search.
    pub(crate) fn look(&mut self, is_searching: bool, now: u64) {
        self.long.look(is_searching, now);
    }

    pub(crate) fn due(&self) -> Option<u64> {
        self.typed.into_iter().chain(self.long.due()).min()
    }

    /// Whether a search takes long enough to be told.
    pub(crate) fn is_long(&self) -> bool {
        self.long.is_long()
    }
}
