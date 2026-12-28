//! What a screen does after a while. It has no clock: whoever runs it says how much time has passed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Due {
    Draw,
    /// A call waits to be sent.
    Call,
    /// An answer came, which may have changed what is saved.
    Answer,
    Save,
    /// Of the author, by its number.
    Own(u64),
}

#[derive(Default)]
pub(crate) struct Timers {
    now: u64,
    waiting: Vec<(u64, Due)>,
}

impl Timers {
    /// Nothing while the one before of this kind still waits.
    pub fn once(&mut self, ms: u64, due: Due) {
        if !self.waiting.iter().any(|(_, known)| *known == due) {
            self.waiting.push((self.now + ms, due));
        }
    }

    pub fn stop(&mut self, due: Due) {
        self.waiting.retain(|(_, known)| *known != due);
    }

    /// The next one that is due before `ms` are over, at its time.
    pub fn next_within(&mut self, ms: u64) -> Option<(u64, Due)> {
        let end = self.now + ms;
        // The first of those at one time: they were asked for in this order.
        let at = self.waiting.iter().map(|(at, _)| *at).min()?;
        let place = self.waiting.iter().position(|(one, _)| *one == at)?;
        if at > end {
            return None;
        }
        let (_, due) = self.waiting.remove(place);
        let passed = at.saturating_sub(self.now);
        self.now = self.now.max(at);
        Some((passed, due))
    }

    pub fn pass(&mut self, ms: u64) {
        self.now += ms;
    }

    /// How long until the next one.
    pub fn wait(&self) -> Option<u64> {
        let at = self.waiting.iter().map(|(at, _)| *at).min()?;
        Some(at.saturating_sub(self.now))
    }
}
