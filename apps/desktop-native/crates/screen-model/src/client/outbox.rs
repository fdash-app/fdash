//! Sends the messages of a session in order, one request at a time. The core passes over numbers it knows, so a request
//! that failed on the way is sent again.

use fdash_contracts::{ScreenMessage, ScreenMessageRepeat};

const RETRY_MS: u64 = 2_000;
/// Something is said so often, so that the core knows that somebody still looks.
const ALIVE_MS: u64 = 45_000;
const MOST_AT_ONCE: usize = 500;

/// Why the core did not take some messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSent {
    /// It does not know the session any more.
    Lost,
    /// Sent again they would be refused again.
    Refused,
    /// Later it may.
    Unreached,
}

/// What an answer of the core led to.
#[derive(Debug, PartialEq)]
pub enum Sent {
    Fine,
    Lost,
    /// This message is given up.
    PassedOver(Box<ScreenMessage>),
}

#[derive(Debug)]
pub struct Outbox {
    waiting: Vec<ScreenMessage>,
    /// So many the core has; the first that waits is the next one.
    taken: u64,
    /// How many messages go at once; fewer while the core refuses some, until it is known which one.
    at_once: usize,
    /// So many are on their way.
    sending: Option<usize>,
    /// Something is new since the last request.
    has_news: bool,
    /// When the next request goes, whatever happened. `None` until the session is open.
    due: Option<u64>,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
            taken: 0,
            at_once: MOST_AT_ONCE,
            sending: None,
            has_news: false,
            due: None,
        }
    }
}

impl Outbox {
    /// The session is open: messages may go. Said again it changes nothing.
    pub fn open(&mut self, now: u64) {
        self.due.get_or_insert(now + ALIVE_MS);
    }

    /// The core has taken everything.
    pub const fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn add(&mut self, messages: Vec<ScreenMessage>) {
        self.has_news |= !messages.is_empty();
        self.waiting.extend(messages);
    }

    pub fn next_wake(&self) -> Option<u64> {
        self.due.filter(|_| self.sending.is_none())
    }

    /// The messages to send now; none of them only says that somebody is there.
    pub fn next(&mut self, now: u64) -> Option<Vec<ScreenMessage>> {
        let is_due = self.next_wake()? <= now;
        if !is_due && !(self.has_news && !self.is_empty()) {
            return None;
        }
        self.has_news = false;
        let messages: Vec<_> = self.waiting.iter().take(self.at_once).cloned().collect();
        self.sending = Some(messages.len());
        Some(messages)
    }

    pub fn answered(&mut self, answer: Result<(), NotSent>, now: u64) -> Sent {
        let count = self.sending.take().unwrap_or_default();
        self.has_news = true;
        match answer {
            Ok(()) => {
                self.taken += self.waiting.drain(..count).count() as u64;
                self.at_once = MOST_AT_ONCE;
                self.due = Some(now + ALIVE_MS);
                Sent::Fine
            }
            Err(NotSent::Unreached) => {
                self.has_news = false;
                self.due = Some(now + RETRY_MS);
                Sent::Fine
            }
            Err(NotSent::Lost) => Sent::Lost,
            Err(NotSent::Refused) if count > 1 => {
                self.at_once = count.div_ceil(2);
                Sent::Fine
            }
            Err(NotSent::Refused) => self.pass_over(),
        }
    }

    /// The number of a refused message has to be used, as the plugin's answers are counted: it asks how everything is now.
    fn pass_over(&mut self) -> Sent {
        match self.waiting.first_mut() {
            None | Some(ScreenMessage::Repeat(_)) => Sent::Lost,
            Some(refused) => {
                let n = self.taken + 1;
                let repeat = ScreenMessage::Repeat(ScreenMessageRepeat { n });
                Sent::PassedOver(Box::new(std::mem::replace(refused, repeat)))
            }
        }
    }
}
