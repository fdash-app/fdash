//! Rows: how a line is divided to fit, counted in the columns of a font whose letters have one width.

use std::collections::VecDeque;
use std::ops::Range;

use unicode_width::UnicodeWidthChar as _;

use crate::encoding::{TextEncoding, steps};
use crate::file::Block;
use crate::lines::{break_length, shown, text_of};
use crate::measure::Measure;

pub const TAB_COLUMNS: usize = 4;

/// A row of a block: its bytes in the block, without a line break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub from: u32,
    pub to: u32,
    /// Whether a line of the file begins with it.
    pub starts_line: bool,
}

/// A character in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Where it begins, from the first byte of the row.
    pub at: usize,
    pub character: char,
    pub columns: usize,
}

/// The characters of a row with the columns they take on a grid.
pub fn cells(row: &[u8], encoding: TextEncoding) -> impl Iterator<Item = Cell> + '_ {
    cells_by(row, encoding, char::width)
}

fn cells_by<'a>(
    row: &'a [u8],
    encoding: TextEncoding,
    width: impl Fn(char) -> Option<usize> + 'a,
) -> impl Iterator<Item = Cell> + 'a {
    let mut column = 0;
    steps(row, encoding).map(move |(at, step)| {
        let character = shown(step.character);
        let columns = if character == '\t' {
            TAB_COLUMNS - column % TAB_COLUMNS
        } else if character.is_ascii() {
            1
        } else {
            width(character).unwrap_or_default()
        };
        column += columns;
        Cell {
            at,
            character,
            columns,
        }
    })
}

/// How many columns a row takes.
pub fn columns_of(row: &[u8], encoding: TextEncoding) -> usize {
    if !encoding.is_utf16() && row.iter().all(|byte| matches!(byte, b' '..=b'~')) {
        return row.len();
    }
    cells(row, encoding).map(|cell| cell.columns).sum()
}

/// The rows of a block; without `columns` every line is one.
pub fn rows_of(
    block: &Block,
    encoding: TextEncoding,
    columns: Option<usize>,
    judge: &dyn Measure,
) -> Vec<Row> {
    let mut told = columns.map_or_else(VecDeque::new, |columns| {
        told_breaks(block, encoding, columns, judge)
    });
    let mut rows = Vec::with_capacity(block.lines.len());
    let mut from = 0;
    for (number, piece) in block.lines.iter().enumerate() {
        let bytes = block.slice(piece.from, piece.to);
        let content = bytes.len() - break_length(bytes, encoding);
        let mut starts_line = piece.starts_line;
        let mut add = |part: Range<usize>| {
            rows.push(Row {
                from: short(from + part.start),
                to: short(from + part.end),
                starts_line,
            });
            starts_line = false;
        };
        let content = bytes.get(..content).unwrap_or_default();
        if let Some((_, places)) = told.pop_front_if(|(line, _)| *line == number) {
            let mut start = 0;
            for place in places {
                add(start..place);
                start = place;
            }
            add(start..content.len());
            from += bytes.len();
            continue;
        }
        match columns {
            // Never more columns than bytes, but for tabs.
            Some(columns) if content.len() > columns || content.contains(&b'\t') => {
                wrap(content, encoding, columns.max(1), judge, &mut add);
            }
            _ => add(0..content.len()),
        }
        from += bytes.len();
    }
    rows
}

/// The lines that only the judge can break, with the places where it does.
fn told_breaks(
    block: &Block,
    encoding: TextEncoding,
    columns: usize,
    judge: &dyn Measure,
) -> VecDeque<(usize, Vec<usize>)> {
    let is_untold = |character: char| !character.is_ascii() && judge.columns(character).is_none();
    let mut asked = String::new();
    let mut numbers = Vec::new();
    for (number, piece) in block.lines.iter().enumerate() {
        let bytes = block.slice(piece.from, piece.to);
        if !encoding.is_utf16() && bytes.is_ascii() {
            continue;
        }
        let text = text_of(bytes, encoding);
        if text.chars().any(is_untold) {
            if !numbers.is_empty() {
                asked.push('\n');
            }
            asked.push_str(&text);
            numbers.push(number);
        }
    }
    if numbers.is_empty() {
        return VecDeque::new();
    }
    let told = judge.breaks(&asked, columns);
    let of_line = |(number, breaks): (usize, Vec<usize>)| {
        let piece = block.lines.get(number)?;
        Some((number, bytes_of(block.slice(piece.from, piece.to), encoding, &breaks)))
    };
    numbers.into_iter().zip(told).filter_map(of_line).collect()
}

/// Places counted in characters as places in the bytes.
fn bytes_of(line: &[u8], encoding: TextEncoding, places: &[usize]) -> Vec<usize> {
    if places.is_empty() {
        return Vec::new();
    }
    let mut wanted = places.iter().peekable();
    let numbered = steps(line, encoding).enumerate();
    numbered
        .filter(|(number, _)| wanted.next_if_eq(&number).is_some())
        .map(|(_, (at, _))| at)
        .collect()
}

/// Breaks behind white space, and inside of a word only when it is longer than a row. White space at the end of a row
/// may reach over it.
fn wrap(
    content: &[u8],
    encoding: TextEncoding,
    columns: usize,
    judge: &dyn Measure,
    add: &mut impl FnMut(Range<usize>),
) {
    let (mut start, mut column) = (0, 0);
    // Where a row may end: the place, and the columns before it.
    let mut last_break = None;
    // Before a wide character and behind one a row may end too.
    let mut was_wide = false;
    let mut previous = None;
    let mut offset = 0;
    while offset < content.len() {
        let rest = content.get(offset..).unwrap_or_default();
        let begun = offset;
        for cell in cells_by(rest, encoding, |each| judge.columns(each)) {
            let at = begun + cell.at;
            let is_behind_sign = previous.is_some_and(|sign| ends_row(sign, cell.character));
            previous = Some(cell.character);
            if (was_wide || cell.columns == 2 || is_behind_sign) && at > start {
                last_break = Some(at);
            }
            was_wide = cell.columns == 2;
            if matches!(cell.character, ' ' | '\t') {
                column += cell.columns;
                last_break = Some(at + (if encoding.is_utf16() { 2 } else { 1 }));
                continue;
            }
            if column + cell.columns > columns && at > start {
                let end = last_break.take().unwrap_or(at);
                add(start..end);
                // The rest of the row is counted again, as a tab stop may be elsewhere now.
                (start, column, offset) = (end, 0, end);
                (was_wide, previous) = (false, None);
                break;
            }
            column += cell.columns;
        }
        if offset == begun {
            break;
        }
    }
    add(start..content.len());
}

/// Whether a row may end between a sign inside of a word and what follows, as browsers have it.
fn ends_row(sign: char, next: char) -> bool {
    match sign {
        '-' => next.is_alphabetic() || matches!(next, '(' | '[' | '{' | '<'),
        '?' => next.is_alphanumeric() || next == '<',
        _ => false,
    }
}

fn short(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}
