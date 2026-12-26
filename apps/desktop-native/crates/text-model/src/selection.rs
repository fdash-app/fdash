//! Selecting with the mouse and copying. A selection is a range of bytes, so it stays when the text goes out of sight.

use crate::bytes::{Missing, index};
use crate::encoding::{TextEncoding, steps};
use crate::file::TextFile;
use crate::lines::shown;
use crate::window::{RowAt, TextWindow, rows};
use crate::wrap::cells;

/// The most that is copied: it is read whole, beside the text that is shown.
pub const MOST_COPIED: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Character,
    Word,
    Line,
}

#[derive(Debug, Default)]
pub struct Selection {
    /// What the press selected, and the range now.
    pressed: Option<(Unit, u64, u64)>,
    range: Option<(u64, u64)>,
    /// Where the pointer is while it is dragged, from the first row and column of the view.
    pub dragged: Option<(f64, f64)>,
}

impl Selection {
    /// The selected bytes, never none of them.
    pub fn range(&self) -> Option<(u64, u64)> {
        self.range.filter(|(from, to)| from < to)
    }

    pub fn set(&mut self, from: u64, to: u64) {
        *self = Self {
            pressed: None,
            range: Some((from, to)),
            dragged: None,
        };
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Begins at a place; the second press takes the word, the third one the line.
    pub fn press(&mut self, window: &TextWindow, row: f64, column: f64, clicks: usize) {
        let unit = match clicks {
            0 | 1 => Unit::Character,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        let Some((from, to)) = unit_at(window, unit, row, column) else {
            return self.clear();
        };
        self.pressed = Some((unit, from, to));
        self.range = Some((from, to));
        self.dragged = Some((row, column));
    }

    /// Goes on up to the pointer, also while the text moves under it.
    pub fn drag(&mut self, window: &TextWindow, row: f64, column: f64) {
        let Some((unit, from, to)) = self.pressed.filter(|_| self.dragged.is_some()) else {
            return;
        };
        self.dragged = Some((row, column));
        if let Some((first, last)) = unit_at(window, unit, row, column) {
            self.range = Some((from.min(first), to.max(last)));
        }
    }
}

/// The bytes of a character's edge, a word or a line at a place of the view.
fn unit_at(window: &TextWindow, unit: Unit, row: f64, column: f64) -> Option<(u64, u64)> {
    let at = row_at(window, row)?;
    let laid = window.blocks.get(at.0)?;
    let (row, begins) = (*laid.rows.get(at.1)?, laid.place(at.1));
    let bytes = laid.bytes_of(row);
    let place = |at: usize| begins + at as u64;
    match unit {
        Unit::Character => {
            let at = edge_at(bytes, window.encoding(), column);
            Some((place(at), place(at)))
        }
        Unit::Word => {
            let (from, to) = word_at(bytes, window.encoding(), column);
            Some((place(from), place(to)))
        }
        Unit::Line => {
            let lines = &laid.block.lines;
            let line = lines
                .iter()
                .find(|line| line.from <= begins && begins < line.to)?;
            Some((line.from, line.to))
        }
    }
}

/// The row at so many rows under the top of the view, the nearest one outside of the text.
fn row_at(window: &TextWindow, row: f64) -> Option<RowAt> {
    let last = rows(window.row_count().checked_sub(1)?);
    let number = (window.scrolled() + row).floor().clamp(0.0, last);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 0 and the number of rows"
    )]
    window.row_at(number as usize)
}

/// The edge of a character nearest to a column.
fn edge_at(row: &[u8], encoding: TextEncoding, column: f64) -> usize {
    let mut before = 0.0;
    for cell in cells(row, encoding) {
        let width = rows(cell.columns);
        if column < before + width / 2.0 {
            return cell.at;
        }
        before += width;
    }
    row.len()
}

fn word_at(row: &[u8], encoding: TextEncoding, column: f64) -> (usize, usize) {
    let kind = |character: char| {
        if character.is_alphanumeric() || character == '_' {
            0
        } else if character.is_whitespace() {
            1
        } else {
            2
        }
    };
    let (mut from, mut last, mut before) = (0, None, 0.0);
    let mut is_found = false;
    for cell in cells(row, encoding) {
        if last != Some(kind(cell.character)) {
            if is_found {
                return (from, cell.at);
            }
            (from, last) = (cell.at, Some(kind(cell.character)));
        }
        before += rows(cell.columns);
        is_found |= column < before;
    }
    if is_found {
        (from, row.len())
    } else {
        (row.len(), row.len())
    }
}

/// The text of some bytes as it is in the file, without the breaks at which long lines are cut.
pub fn copied(file: &mut TextFile, from: u64, to: u64) -> Result<String, Missing> {
    let encoding = file.encoding;
    let bytes = file.bytes.read(from, to)?;
    let mut text = String::with_capacity(index(to.saturating_sub(from)));
    let mut before = None;
    for (_, step) in steps(&bytes, encoding) {
        // A line break of two characters is one.
        if before == Some('\r') && step.character == Some('\n') {
            text.pop();
        }
        before = step.character;
        text.push(shown(before));
    }
    Ok(text)
}
