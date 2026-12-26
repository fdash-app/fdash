//! Selecting with the mouse on the grid.

use fdash_text_model::{TextAct, TextEncoding};

use crate::wrap::cells;
use crate::{GridViewer, number, whole};

/// How often the text moves while the pointer is dragged past its edge.
const PULL_MS: u64 = 30;
const MOST_PULLED: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Character,
    Word,
    Line,
}

/// Where the mouse is: rows and columns from the first ones that are seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerAct {
    Pressed {
        row: f64,
        column: f64,
        clicks: usize,
    },
    Dragged {
        row: f64,
        column: f64,
    },
    Released,
}

#[derive(Debug, Default)]
pub struct Pointer {
    /// What the press selected.
    pressed: Option<(Unit, u64, u64)>,
    /// Where it is while it is dragged, from the first row and column of the view.
    dragged: Option<(f64, f64)>,
    pub pull_due: Option<u64>,
}

impl GridViewer {
    pub(super) fn point(&mut self, act: PointerAct) {
        match act {
            PointerAct::Pressed {
                row,
                column,
                clicks,
            } => self.press(row, column, clicks),
            PointerAct::Dragged { row, column } => self.drag(row, column),
            PointerAct::Released => self.pointer.dragged = None,
        }
    }

    /// Begins at a place; the second press takes the word, the third one the line.
    fn press(&mut self, row: f64, column: f64, clicks: usize) {
        let unit = match clicks {
            0 | 1 => Unit::Character,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        self.pointer = Pointer::default();
        let Some((from, to)) = self.unit_at(unit, row, self.text_column(column)) else {
            return self.text.act(TextAct::Selected(None));
        };
        self.text.act(TextAct::Pressed);
        self.text.act(TextAct::Selected(Some((from, to))));
        self.pointer = Pointer {
            pressed: Some((unit, from, to)),
            dragged: Some((row, column)),
            pull_due: None,
        };
    }

    /// Goes on up to the pointer, also while the text moves under it.
    fn drag(&mut self, row: f64, column: f64) {
        let column_in_text = self.text_column(column);
        let pointer = &mut self.pointer;
        let Some((unit, from, to)) = pointer.pressed.filter(|_| pointer.dragged.is_some()) else {
            return;
        };
        pointer.dragged = Some((row, column));
        if let Some((first, last)) = self.unit_at(unit, row, column_in_text) {
            let range = (from.min(first), to.max(last));
            self.text.act(TextAct::Selected(Some(range)));
        }
    }

    /// A column of the view as one of the row.
    fn text_column(&self, column: f64) -> f64 {
        column - number(self.text.number_columns()) + self.left
    }

    /// Moves the text while the pointer is dragged past its edge.
    pub(super) fn pull(&mut self) {
        let (height, now) = (self.height, self.now);
        let pointer = &mut self.pointer;
        let past = |(row, _): &(f64, f64)| row.min(0.0) + (row - height).max(0.0);
        let Some((row, column)) = pointer.dragged.filter(|place| past(place) != 0.0) else {
            pointer.pull_due = None;
            return;
        };
        if pointer.pull_due.is_none_or(|due| due <= now) {
            pointer.pull_due = Some(now + PULL_MS);
            let past = past(&(row, column));
            self.scroll_by(past.clamp(-MOST_PULLED, MOST_PULLED));
            self.drag(row, column);
        }
    }

    /// The bytes of a character's edge, a word or a line at a place of the view, or the nearest one outside of the text.
    fn unit_at(&self, unit: Unit, row: f64, column: f64) -> Option<(u64, u64)> {
        let last = (self.total() - 1.0).max(0.0);
        let row = (self.scrolled() + row).clamp(0.0, last);
        let (loaded, row) = self.row_at(whole(row))?;
        let row = self.row_of(loaded, row)?;
        let (begins, bytes) = (row.place(&loaded.block), row.bytes_in(&loaded.block));
        let place = |at: usize| begins + at as u64;
        let encoding = self.text.encoding();
        match unit {
            Unit::Character => {
                let at = edge_at(bytes, encoding, column);
                Some((place(at), place(at)))
            }
            Unit::Word => {
                let (from, to) = word_at(bytes, encoding, column);
                Some((place(from), place(to)))
            }
            Unit::Line => {
                let mut lines = loaded.block.lines.iter();
                let line = lines.find(|line| line.from <= begins && begins < line.to)?;
                Some((line.from, line.to))
            }
        }
    }
}

/// The edge of a character nearest to a column.
fn edge_at(row: &[u8], encoding: TextEncoding, column: f64) -> usize {
    let mut before = 0.0;
    for cell in cells(row, encoding) {
        let width = number(cell.columns);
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
        before += number(cell.columns);
        is_found |= column < before;
    }
    if is_found {
        (from, row.len())
    } else {
        (row.len(), row.len())
    }
}
