//! Following a file that grows: while it is on and the end is in view, the end stays in view.

use fdash_contracts::REST_MS;

use super::said::SaidKey;
use crate::reader::WhyNotRead;

/// A log that is rotated is missing for a moment. One that is away for longer is asked for less often.
const OFTEN: u32 = 10;
const SELDOM_MS: u64 = 10_000;

#[derive(Debug, Default)]
pub(crate) struct Follow {
    is_on: bool,
    is_asking: bool,
    /// The end shown last. What the file has now is no measure: any read may have told of more.
    shown: u64,
    failures: u32,
    due: Option<u64>,
    /// It was out of sight: the next question does not wait.
    was_away: bool,
    news: Option<SaidKey>,
    /// Why the file cannot be read, once that is no matter of a moment.
    reason: Option<WhyNotRead>,
}

impl Follow {
    pub(crate) fn is_on(&self) -> bool {
        self.is_on
    }

    pub(crate) fn is_asking(&self) -> bool {
        self.is_asking
    }

    pub(crate) fn news(&self) -> Option<SaidKey> {
        self.news
    }

    pub(crate) fn reason(&self) -> Option<&WhyNotRead> {
        self.reason.as_ref()
    }

    /// The next question does not wait.
    pub(crate) fn hurry(&mut self, now: u64) {
        self.due = self.due.map(|_| now);
    }

    pub(crate) fn due(&self) -> Option<u64> {
        self.due
    }

    /// The end shown last, which has to be in view for more.
    pub(crate) fn shown(&self) -> u64 {
        self.shown
    }

    /// The end has to be shown then.
    pub(crate) fn start(&mut self, now: u64) {
        *self = Self {
            is_on: true,
            // Who goes elsewhere before the end was shown is not at the end.
            shown: u64::MAX,
            due: Some(now),
            ..Self::default()
        };
    }

    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Nobody sees it for a while.
    pub(crate) fn rest(&mut self) {
        self.due = None;
        self.was_away = true;
    }

    /// The end is shown.
    pub(crate) fn reached(&mut self, end: u64) {
        self.shown = end;
    }

    /// Whether to ask now what was added; it goes on, or pauses while the end is not in view.
    pub(crate) fn asks(&mut self, now: u64, is_at_end: bool) -> bool {
        if !self.is_on || self.is_asking {
            return false;
        }
        if !is_at_end {
            self.due = None;
            return false;
        }
        // How long the answer took says nothing of the disk: it came over a line, and the device may have slept.
        let rest = if self.was_away { 0 } else { REST_MS };
        let due = *self.due.get_or_insert(now + rest);
        if now < due {
            return false;
        }
        self.due = None;
        self.was_away = false;
        self.is_asking = true;
        true
    }

    pub(crate) fn answered(&mut self) {
        if self.failures > 0 {
            self.news = None;
        }
        self.reason = None;
        self.failures = 0;
        self.is_asking = false;
    }

    /// The file could not be read. It is still followed, as it may come back.
    pub(crate) fn missed(&mut self, why: WhyNotRead, now: u64) {
        self.is_asking = false;
        self.failures = self.failures.saturating_add(1);
        self.news = Some(SaidKey::CannotRead);
        if self.failures >= OFTEN {
            self.due = Some(now + SELDOM_MS);
            self.reason = Some(why);
        }
    }

    /// The file is another one, which is read from the beginning of its life; its end has to be shown.
    pub(crate) fn anew(&mut self) {
        self.is_asking = false;
        self.reason = None;
        self.failures = 0;
        self.news = Some(SaidKey::StartedAnew);
    }
}
