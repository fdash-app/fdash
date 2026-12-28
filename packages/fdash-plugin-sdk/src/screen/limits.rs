//! What a screen may have at most: `SCREEN_LIMITS` of the contracts (`screen-limits.test.ts` compares them).

pub(crate) const UPDATE_BYTES: usize = 512 * 1024;
pub(crate) const ELEMENTS: usize = 2_000;
pub(crate) const DEPTH: usize = 12;
pub(crate) const ROWS_AT_ONCE: usize = 400;
pub(crate) const LABEL: usize = 1_000;
/// Files with a listener.
pub(crate) const WATCHED_FILES: usize = 32;
/// Files on each side of the one that a viewer shows.
#[cfg(any(test, feature = "testing"))]
pub(crate) const NEIGHBOURS: usize = 50;
/// Calls in one update.
pub(crate) const CALLS_AT_ONCE: usize = 100;
/// A text of the plugin's own in a view, in UTF-8.
pub(crate) const OWN_TEXT_BYTES: usize = 256 * 1024;
/// Where a long line of a text may be broken, in bytes.
pub(crate) const BROKEN_LINE_LEAST: u64 = 1024;
pub(crate) const BROKEN_LINE_MOST: u64 = 16 * 1024;
/// What a tab keeps, and what is remembered.
pub(crate) const KEPT_BYTES: usize = 16 * 1024;
