//! What a screen may have at most: `SCREEN_LIMITS` of the contracts (`screen-limits.test.ts` compares them).

pub(crate) const UPDATE_BYTES: usize = 512 * 1024;
pub(crate) const ELEMENTS: usize = 2_000;
pub(crate) const DEPTH: usize = 12;
pub(crate) const ROWS_AT_ONCE: usize = 400;
pub(crate) const LABEL: usize = 1_000;
/// Files with a listener.
pub(crate) const WATCHED_FILES: usize = 32;
/// Calls in one update.
pub(crate) const CALLS_AT_ONCE: usize = 100;
/// What a tab keeps, and what is remembered.
pub(crate) const KEPT_BYTES: usize = 16 * 1024;
