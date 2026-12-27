//! What fdash tells of a screen that nobody sees any more.

use crate::session::{Notice, ScreenView, not_stored, number_of};
use crate::typed::{Unstored, text_value};

#[derive(Debug, Clone, Copy)]
pub struct LastWords {
    /// Its plugin went, not its tab.
    is_gone: bool,
    /// The last notice that the user could read before the tab was closed.
    seen: u64,
}

impl LastWords {
    /// Nobody sees it from now on; `view`: what the user saw last.
    pub fn new(is_gone: bool, view: Option<&ScreenView>) -> Self {
        let last = view.and_then(|view| view.notices.list().last());
        Self {
            is_gone,
            seen: last.map(number_of).unwrap_or_default(),
        }
    }

    /// `notices`: as they were in the end; `left`: what was typed and not stored. Of a tab that the user closed only those
    /// texts are told that no reason stood beside, as the others were seen; of a screen that went all.
    pub fn of(self, notices: &[Notice], left: &[Unstored]) -> Vec<Notice> {
        let unseen = notices.iter().filter(|one| number_of(one) > self.seen);
        let is_told =
            |one: &&Unstored| self.is_gone || (one.is_waiting && one.draft.problem.is_none());
        let texts = left.iter().filter(is_told).map(|one| {
            let text = text_value(&one.draft.value);
            not_stored(one.label.clone(), text, one.draft.problem.clone())
        });
        unseen.cloned().chain(texts).collect()
    }
}
