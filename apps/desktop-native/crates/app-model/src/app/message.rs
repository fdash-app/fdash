//! The line that tells the user what happened.

use super::App;

/// How long an information stays; an error stays until it is dismissed.
const MESSAGE_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageTone {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub tone: MessageTone,
    pub(super) until: Option<u64>,
}

impl App {
    pub(super) fn tell(&mut self, text: String, tone: MessageTone) {
        let until = (tone == MessageTone::Info).then_some(self.now + MESSAGE_MS);
        self.message = Some(Message { text, tone, until });
    }
}
