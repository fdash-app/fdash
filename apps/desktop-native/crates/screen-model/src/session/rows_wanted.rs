//! Which rows of a table the plugin is asked for.

use crate::described::RowWindow;
use crate::limits;

/// Rows asked for on both sides of those in view, and how near the end of them one may come before more are asked for.
const AROUND: i64 = 80;
const NEAR: i64 = 30;
/// Windows begin at multiples of this, so scrolling a little back and forth asks for nothing.
const STEP: i64 = 20;

/// What a plugin describes before it was asked.
pub const FIRST_ROWS: RowWindow = RowWindow {
    from: 0,
    count: 60,
    n: 0,
};

/// The first row to ask for and how many, when those from `first` up to `end` are in view; `None` when the ones asked for
/// do.
pub fn rows_wanted(
    (first, end): (i64, i64),
    row_count: i64,
    asked: RowWindow,
) -> Option<(i64, i64)> {
    let is_enough = (first - NEAR).max(0) >= asked.from
        && (end + NEAR).min(row_count) <= asked.from + asked.count;
    if is_enough {
        return None;
    }
    let from = ((first - AROUND).div_euclid(STEP) * STEP).max(0);
    let steps = (end + AROUND - from + STEP - 1).div_euclid(STEP);
    Some((from, (steps * STEP).min(limits::ROWS_AT_ONCE)))
}
