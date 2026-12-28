//! Something that is only said to go on when it takes long.

/// How long it may take until it is said, with a way to stop it.
const LONG_MS: u64 = 300;

#[derive(Debug, Default)]
pub(crate) struct Long {
    due: Option<u64>,
    is_long: bool,
}

impl Long {
    /// To be called after everything that may begin or end it.
    pub(crate) fn look(&mut self, is_busy: bool, now: u64) {
        if !is_busy {
            *self = Self::default();
        } else if !self.is_long {
            let due = *self.due.get_or_insert(now + LONG_MS);
            self.is_long = now >= due;
        }
    }

    pub(crate) fn is_long(&self) -> bool {
        self.is_long
    }

    pub(crate) fn due(&self) -> Option<u64> {
        self.due.filter(|_| !self.is_long)
    }
}
