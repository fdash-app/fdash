//! What fdash itself has to tell about the screen; the renderer says it in the user's language.

pub use fdash_contracts::CarriedScreenNoticesItem as Notice;
use fdash_contracts::{
    CarriedScreenNoticesItemNotStored, CarriedScreenNoticesItemOpenedAgain,
    CarriedScreenNoticesItemPasteCut,
};
use fdash_json::WireText;

use crate::typed::DraftProblem;

/// The newest are what the user can still act on.
const MOST: usize = 10;

#[derive(Debug, Clone, Default)]
pub struct Notices {
    list: Vec<Notice>,
    last: u64,
}

impl Notices {
    pub fn from(list: Vec<Notice>) -> Self {
        let last = list.last().map(number_of).unwrap_or_default();
        Self { list, last }
    }

    pub fn list(&self) -> &[Notice] {
        &self.list
    }

    /// Answers the number the notice got.
    pub fn tell(&mut self, mut news: Notice) -> u64 {
        self.last += 1;
        match &mut news {
            Notice::NotStored(one) => one.n = self.last,
            Notice::OpenedAgain(one) => one.n = self.last,
            Notice::PasteCut(one) => one.n = self.last,
        }
        self.list.push(news);
        let over = self.list.len().saturating_sub(MOST);
        self.list.drain(..over);
        self.last
    }

    /// What was typed into `label` never reached the plugin, and has no field any more.
    pub fn not_stored(
        &mut self,
        label: WireText,
        text: WireText,
        problem: Option<DraftProblem>,
    ) -> u64 {
        self.tell(not_stored(label, text, problem))
    }

    pub fn drop(&mut self, n: u64) {
        self.list.retain(|notice| number_of(notice) != n);
    }
}

pub fn not_stored(label: WireText, text: WireText, problem: Option<DraftProblem>) -> Notice {
    Notice::NotStored(CarriedScreenNoticesItemNotStored {
        n: 0,
        label,
        text,
        problem,
    })
}

/// Only the first `taken` of the pasted lines counted.
pub const fn paste_cut(taken: u64, lines: u64) -> Notice {
    Notice::PasteCut(CarriedScreenNoticesItemPasteCut { n: 0, taken, lines })
}

/// The plugin did something wrong, and its screen was opened again.
pub const fn opened_again(reason: WireText) -> Notice {
    Notice::OpenedAgain(CarriedScreenNoticesItemOpenedAgain { n: 0, reason })
}

pub const fn number_of(notice: &Notice) -> u64 {
    match notice {
        Notice::NotStored(one) => one.n,
        Notice::OpenedAgain(one) => one.n,
        Notice::PasteCut(one) => one.n,
    }
}
