//! What the width of the tab allows, in rem. Only the functions here and in `columns` decide by it, never the author nor a
//! drawn part.

use std::collections::BTreeSet;

use fdash_contracts::ScreenElementSplitShare as Share;

/// From this width on the details of a split stand beside what they belong to.
const SPLIT_FROM: f64 = 64.0;
/// Below this width a table shows its `narrow` columns below the first one, or not at all, and a footer no quiet texts.
const NARROW_BELOW: f64 = 34.0;
/// The least width of each side of a split.
const LEAST_SIDE: f64 = 20.0;

/// Where the border to the details stands, in percent from the left, and between what it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailsBorder {
    pub ratio: f64,
    pub min: f64,
    pub max: f64,
}

/// `moved` is where the user put it.
pub fn details_border(
    width_in_rem: f64,
    share: Option<Share>,
    moved: Option<f64>,
) -> DetailsBorder {
    let wanted = moved.unwrap_or(match share {
        Some(Share::Less) => 200.0 / 3.0,
        None => 50.0,
        Some(Share::More) => 100.0 / 3.0,
    });
    // In a tab too narrow for both, each gets a half.
    let min = (100.0 * LEAST_SIDE / width_in_rem).min(50.0);
    let max = 100.0 - min;
    DetailsBorder {
        ratio: wanted.clamp(min, max),
        min,
        max,
    }
}

pub fn stand_beside(width_in_rem: f64) -> bool {
    width_in_rem >= SPLIT_FROM
}

pub(super) fn is_narrow_table(width_in_rem: f64) -> bool {
    width_in_rem < NARROW_BELOW
}

pub(super) fn shows_notes(width_in_rem: f64) -> bool {
    width_in_rem >= NARROW_BELOW
}

/// Which buttons of a bar stand in `room`, given the widths of all, the gap between them and the width of the menu that
/// takes the others; in whatever unit, as long as it is one. Those in `always` stand in any room.
pub fn fitting(
    widths: &[f64],
    room: f64,
    (gap, menu): (f64, f64),
    always: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let mut shown: BTreeSet<usize> = (0..widths.len()).collect();
    let mut taken = widths.iter().map(|width| width + gap).sum::<f64>() - gap;
    if taken <= room {
        return shown;
    }
    for (at, width) in widths.iter().enumerate().rev() {
        if taken + gap + menu <= room {
            break;
        }
        if !always.contains(&at) {
            shown.remove(&at);
            taken -= width + gap;
        }
    }
    shown
}
