//! Rows: how a line is divided to fit, counted in the columns of a font whose letters have one width.

use std::ops::Range;

use unicode_width::UnicodeWidthChar as _;

use crate::encoding::{TextEncoding, steps};
use crate::file::Block;
use crate::lines::{break_length, shown};

pub const TAB_COLUMNS: usize = 4;

/// A row of a block: its bytes in the block, without a line break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub from: u32,
    pub to: u32,
    /// Whether a line of the file begins with it.
    pub starts_line: bool,
}

impl Row {
    /// Where it begins in the file.
    pub fn place(self, block: &Block) -> u64 {
        block.from + u64::from(self.from)
    }

    pub fn bytes_in(self, block: &Block) -> &[u8] {
        block.slice(self.place(block), block.from + u64::from(self.to))
    }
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
    let mut column = 0;
    steps(row, encoding).map(move |(at, step)| {
        let character = shown(step.character);
        let columns = if character == '\t' {
            TAB_COLUMNS - column % TAB_COLUMNS
        } else if character.is_ascii() {
            1
        } else {
            character.width().unwrap_or_default()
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
pub fn rows_of(block: &Block, encoding: TextEncoding, columns: Option<usize>) -> Vec<Row> {
    let mut rows = Vec::with_capacity(block.lines.len());
    let mut from = 0;
    for piece in &block.lines {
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
        match columns {
            // Never more columns than bytes, but for tabs.
            Some(columns) if content.len() > columns || content.contains(&b'\t') => {
                wrap(content, encoding, columns.max(1), &mut add);
            }
            _ => add(0..content.len()),
        }
        from += bytes.len();
    }
    rows
}

/// Breaks behind white space, and inside of a word only when it is longer than a row. White space at the end of a row
/// may reach over it.
fn wrap(
    content: &[u8],
    encoding: TextEncoding,
    columns: usize,
    add: &mut impl FnMut(Range<usize>),
) {
    let (mut start, mut column) = (0, 0);
    // Where a row may end: the place, and the columns before it.
    let mut last_break = None;
    // Before a wide character and behind one a row may end too.
    let mut was_wide = false;
    let mut offset = 0;
    while offset < content.len() {
        let rest = content.get(offset..).unwrap_or_default();
        let begun = offset;
        for cell in cells(rest, encoding) {
            let at = begun + cell.at;
            if (was_wide || cell.columns == 2) && at > start {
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
                was_wide = false;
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

fn short(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}
