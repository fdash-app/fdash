//! How a table stands in its width, so that no column ever vanishes by accident.

use std::collections::HashMap;

pub use fdash_contracts::ScreenColumnNarrow as ColumnAway;
use fdash_contracts::{ScreenColumn, ScreenColumnKind, ScreenColumnWidth};
use fdash_json::WireText;

use super::width::is_narrow_table;
use crate::ordered::Ordered;

/// The least width by the kind of a column: under it nobody can read what it shows.
const LEAST_WIDE: f64 = 10.0;
const LEAST_USUAL: f64 = 5.0;
/// A letter and the room beside a text, a little more than any density takes.
const LETTER: f64 = 0.55;
const BESIDE_TEXT: f64 = 0.75;
/// A column as wide as what it shows keeps its title, so far, and a number its digits.
const TITLE_LETTERS: (u32, u32) = (3, 16);
const DIGITS: u32 = 6;
/// The scroll bar and the padding of a row, a tick box, the menu button, a picture.
const AROUND_ROW: f64 = 1.75;
const AROUND_TICKS: f64 = 2.75;
const AROUND_ACTIONS: f64 = 3.25;
const AROUND_PICTURES: f64 = 4.0;

/// What a table shows besides its columns.
#[derive(Debug, Clone, Copy, Default)]
pub struct TableParts {
    pub ticks: bool,
    pub actions: bool,
    pub pictures: bool,
}

/// Which columns have a place of their own, by their keys. A column that is away goes to the second line of the first
/// column, or is not shown.
#[derive(Debug, Clone, Default)]
pub struct TableRoom {
    /// Little width: the details are for editing, a tap opens them.
    pub is_narrow: bool,
    /// The least width of each column that stays, in rem.
    pub least: Ordered<WireText, f64>,
    pub away: HashMap<WireText, ColumnAway>,
}

pub fn is_fit_column(column: &ScreenColumn) -> bool {
    match column.width {
        Some(width) => width == ScreenColumnWidth::Fit,
        None => column.kind == Some(ScreenColumnKind::Number),
    }
}

fn least_of(column: &ScreenColumn) -> f64 {
    if !is_fit_column(column) {
        let is_wide = column.width == Some(ScreenColumnWidth::Wide);
        return if is_wide { LEAST_WIDE } else { LEAST_USUAL };
    }
    let (least, most) = TITLE_LETTERS;
    let title = u32::try_from(column.title.units().count()).unwrap_or(most);
    let is_number = column.kind == Some(ScreenColumnKind::Number);
    let digits = if is_number { DIGITS } else { 0 };
    f64::from(title.clamp(least, most).max(digits)) * LETTER + BESIDE_TEXT
}

/// In a narrow table the columns marked `narrow` have no place of their own. In any other they go only when the least
/// widths do not fit: first those marked `hide`, then those marked `below`, then the others, which stand below too; of
/// each the last one first. The first column always stays.
pub fn table_room(
    columns: &[ScreenColumn],
    width_in_rem: Option<f64>,
    parts: TableParts,
) -> TableRoom {
    let is_narrow = width_in_rem.is_some_and(is_narrow_table);
    let least = columns.iter().map(|one| (one.key.clone(), least_of(one)));
    let mut least: Ordered<WireText, f64> = least.collect();
    let mut away = HashMap::new();
    let others = columns.get(1..).unwrap_or_default();
    let mut send = |column: &ScreenColumn, least: &mut Ordered<WireText, f64>| {
        away.insert(
            column.key.clone(),
            column.narrow.unwrap_or(ColumnAway::Below),
        );
        least.remove(&column.key);
    };
    if is_narrow {
        for column in others.iter().filter(|one| one.narrow.is_some()) {
            send(column, &mut least);
        }
    }
    let part = |is_there: bool, width: f64| if is_there { width } else { 0.0 };
    let around = AROUND_ROW
        + part(parts.ticks, AROUND_TICKS)
        + part(parts.actions, AROUND_ACTIONS)
        + part(parts.pictures, AROUND_PICTURES);
    for kind in [Some(ColumnAway::Hide), Some(ColumnAway::Below), None] {
        for column in others.iter().rev().filter(|one| one.narrow == kind) {
            let needed = around + least.values().sum::<f64>();
            let is_too_wide = width_in_rem.is_some_and(|width| needed > width);
            if least.contains(&column.key) && is_too_wide {
                send(column, &mut least);
            }
        }
    }
    TableRoom {
        is_narrow,
        least,
        away,
    }
}
