//! What is said to the plugin: numbered from 1 without a gap, and taken away by whoever sends it.

use fdash_contracts::ScreenMessage;

#[derive(Debug, Default)]
pub struct Speech {
    said: u64,
    waiting: Vec<ScreenMessage>,
}

impl Speech {
    /// `said`: the last number of the window that had the session before.
    pub const fn from(said: u64) -> Self {
        Self {
            said,
            waiting: Vec::new(),
        }
    }

    /// The number of the last message.
    pub const fn said(&self) -> u64 {
        self.said
    }

    /// Answers the number of the message.
    pub fn say(&mut self, make: impl FnOnce(u64) -> ScreenMessage) -> u64 {
        self.said += 1;
        self.waiting.push(make(self.said));
        self.said
    }

    pub fn take(&mut self) -> Vec<ScreenMessage> {
        std::mem::take(&mut self.waiting)
    }
}
