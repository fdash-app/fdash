//! Following a file that grows: while it is on and the end is in view, the end stays in view.

use fdash_contracts::rest_after_look;

use super::said::SaidKey;

/// A log that is rotated is missing for a moment.
const MOST_FAILURES: u32 = 10;

#[derive(Debug, Default)]
pub(crate) struct Follow {
    is_on: bool,
    is_asking: bool,
    /// The end shown last. What the file has now is no measure: any read may have told of more.
    shown: u64,
    failures: u32,
    due: Option<u64>,
    /// When the last question was asked, until its answer was seen.
    asked: Option<u64>,
    news: Option<SaidKey>,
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
            due: Some(now),
            ..Self::default()
        };
    }

    pub(crate) fn stop(&mut self) {
        *self = Self::default();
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
            self.asked = None;
            return false;
        }
        let due = *self.due.get_or_insert_with(|| {
            let took = self
                .asked
                .take()
                .map_or(0, |asked| now.saturating_sub(asked));
            now + rest_after_look(took)
        });
        if now < due {
            return false;
        }
        self.due = None;
        self.asked = Some(now);
        self.is_asking = true;
        true
    }

    pub(crate) fn answered(&mut self) {
        if self.failures > 0 {
            self.news = None;
        }
        self.failures = 0;
        self.is_asking = false;
    }

    /// The file could not be read. `true` when that was too often: it is not followed any more.
    pub(crate) fn missed(&mut self) -> bool {
        self.is_asking = false;
        self.failures += 1;
        self.news = Some(SaidKey::CannotRead);
        let is_over = self.failures >= MOST_FAILURES;
        if is_over {
            self.stop();
        }
        is_over
    }

    /// The file is another one, which is read from the beginning of its life; its end has to be shown.
    pub(crate) fn anew(&mut self) {
        self.is_asking = false;
        self.failures = 0;
        self.news = Some(SaidKey::StartedAnew);
    }
}
