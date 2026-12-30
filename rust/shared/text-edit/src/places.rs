//! Lines and columns of a text, both counted from 1.

use crate::letters::LINE_FEED;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub line: usize,
    /// In letters, so one of two units counts once.
    pub column: usize,
}

pub(crate) fn place_of(units: &[u16], unit: usize) -> Place {
    let before = units.get(..unit).unwrap_or(units);
    let feeds = before.iter().filter(|unit| **unit == LINE_FEED).count();
    let in_line = before.iter().rev().take_while(|unit| **unit != LINE_FEED);
    let is_letter = |unit: &&u16| !(0xdc00..0xe000).contains(*unit);
    Place {
        line: feeds + 1,
        column: in_line.filter(is_letter).count() + 1,
    }
}

/// Where a line begins; the last one for a number that is too high.
pub(crate) fn start_of_line(units: &[u16], line: usize) -> usize {
    let starts = units.iter().enumerate();
    let starts = starts.filter_map(|(at, unit)| (*unit == LINE_FEED).then_some(at + 1));
    starts
        .take(line.saturating_sub(1))
        .last()
        .unwrap_or_default()
}
