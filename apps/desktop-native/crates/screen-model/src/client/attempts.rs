//! How often a screen was opened in a row without lasting.

/// Openings in a row that ended with an error before fdash stops and asks the user.
const MOST: u64 = 4;
/// The wait grows with every opening, up to so many times the first one.
const LONGEST: u64 = 8;

#[derive(Debug, Default)]
pub struct Attempts(u64);

impl Attempts {
    /// One more is needed; answers how long to wait for it, when `ms` is the first wait.
    pub fn next(&mut self, ms: u64) -> u64 {
        self.0 += 1;
        ms.saturating_mul(self.0.min(LONGEST))
    }

    pub const fn are_too_many(&self) -> bool {
        self.0 > MOST
    }

    /// It lasted, or the user wants to try.
    pub const fn reset(&mut self) {
        self.0 = 0;
    }
}
