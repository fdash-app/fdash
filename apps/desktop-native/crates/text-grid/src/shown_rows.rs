//! The rows of a text that are seen, as pieces of one look each: what is selected, found or gone to is marked.

use fdash_contracts::TextFrameDto;
use fdash_text_model::TextMatch;

use crate::bars::BarView;
use crate::wrap::cells;
use crate::{GridViewer, whole};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceMark {
    Selected,
    /// The match gone to.
    Current,
    Found,
}

/// Characters beside each other that look the same; each takes as many columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPiece {
    /// From the first column that is seen.
    pub column: usize,
    pub text: String,
    /// 2 for characters that take two columns.
    pub columns_each: usize,
    /// All of them together.
    pub columns: usize,
    pub mark: Option<PieceMark>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRowView {
    pub number: Option<String>,
    pub pieces: Vec<TextPiece>,
}

/// All that is drawn of a text on the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBody {
    /// How much fits, as it was told last: rows and columns.
    pub size: (f64, usize),
    pub frame: TextFrameDto,
    pub down: Option<BarView>,
    pub across: Option<BarView>,
    /// Which part of the first row is scrolled out of sight.
    pub hidden: f64,
    /// Which part of the first column is.
    pub hidden_across: f64,
    /// The columns of the numbers; 0 without them.
    pub number_columns: usize,
    pub rows: Vec<TextRowView>,
}

impl GridViewer {
    pub fn body(&self) -> TextBody {
        let frame = self.text.frame();
        TextBody {
            size: (self.height, self.width),
            down: self.down(frame.bar.as_ref()),
            across: self.across(),
            frame,
            hidden: self.hidden,
            hidden_across: self.left.fract(),
            number_columns: self.text.number_columns(),
            rows: self.shown_rows(),
        }
    }

    fn shown_rows(&self) -> Vec<TextRowView> {
        let mut seen = Vec::new();
        let (from, mut before) = (whole(self.scrolled()), 0);
        let to = from + whole((self.hidden + self.height).ceil());
        for loaded in self.text.blocks() {
            let rows = self.rows(loaded.id);
            let (first, last) = (from.saturating_sub(before), to.saturating_sub(before));
            before += rows.len();
            if first >= rows.len() || last == 0 {
                continue;
            }
            let begun = rows.iter().take(first).filter(|row| row.starts_line);
            let line = self.text.lines_before(loaded);
            let mut line = line.map(|before| before + begun.count() as u64);
            for row in rows.iter().take(last).skip(first) {
                line = line.map(|line| line + u64::from(row.starts_line));
                seen.push(TextRowView {
                    number: line
                        .filter(|_| row.starts_line)
                        .map(|line| line.to_string()),
                    pieces: self.pieces(row.place(&loaded.block), row.bytes_in(&loaded.block)),
                });
            }
        }
        seen
    }

    /// The part of a row that is seen.
    fn pieces(&self, begins: u64, bytes: &[u8]) -> Vec<TextPiece> {
        let left = whole(self.left);
        // One more on each side may be seen in part.
        let end = left + self.text_columns() + 1;
        let mut looks = Looks::new(self, begins);
        let mut pieces: Vec<TextPiece> = Vec::new();
        let mut column = 0;
        for cell in cells(bytes, self.text.encoding()) {
            let at = column;
            column += cell.columns;
            if column <= left && cell.columns > 0 {
                continue;
            }
            if at >= end {
                break;
            }
            let mark = looks.at(begins + cell.at as u64);
            let is_tab = cell.character == '\t';
            let is_cut = at < left;
            let columns_each = if is_tab || is_cut { 1 } else { cell.columns };
            let goes_on = pieces.last().is_some_and(|piece| {
                piece.mark == mark && (columns_each == 0 || piece.columns_each == columns_each)
            });
            if !goes_on {
                pieces.push(TextPiece {
                    column: at.max(left) - left,
                    text: String::new(),
                    columns_each: columns_each.max(1),
                    columns: 0,
                    mark,
                });
            }
            if let Some(piece) = pieces.last_mut() {
                piece.columns += column - at.max(left);
                if is_tab || is_cut {
                    let spaces = column - at.max(left);
                    piece.text.extend(std::iter::repeat_n(' ', spaces));
                } else {
                    piece.text.push(cell.character);
                }
            }
        }
        let break_at = begins + bytes.len() as u64;
        if self.is_break_selected(break_at) && (left..end).contains(&column) {
            pieces.push(TextPiece {
                column: column - left,
                text: " ".to_owned(),
                columns_each: 1,
                columns: 1,
                mark: Some(PieceMark::Selected),
            });
        }
        pieces
    }

    /// Whether the line break behind a row is selected.
    fn is_break_selected(&self, at: u64) -> bool {
        let is_selected = |(from, to): (u64, u64)| (from..to).contains(&at);
        self.text.selected().is_some_and(is_selected) && {
            // Else the next row goes on with the same line.
            let row = self.row_at(whole(self.rows_before(at)));
            row.and_then(|(loaded, row)| Some(self.row_of(loaded, row)?.place(&loaded.block)))
                != Some(at)
        }
    }
}

/// The marks along a row, asked in the order of the bytes.
struct Looks<'a> {
    selected: Option<(u64, u64)>,
    current: Option<TextMatch>,
    found: &'a [TextMatch],
}

impl<'a> Looks<'a> {
    fn new(viewer: &'a GridViewer, begins: u64) -> Self {
        let (current, found) = viewer.text.marked();
        let behind = found.partition_point(|found| found.byte + found.bytes <= begins);
        Self {
            selected: viewer.text.selected(),
            current,
            found: found.get(behind..).unwrap_or_default(),
        }
    }

    fn at(&mut self, byte: u64) -> Option<PieceMark> {
        let holds = |found: &TextMatch| (found.byte..found.byte + found.bytes).contains(&byte);
        while let Some((first, rest)) = self.found.split_first()
            && first.byte + first.bytes <= byte
        {
            self.found = rest;
        }
        if self
            .selected
            .is_some_and(|(from, to)| (from..to).contains(&byte))
        {
            Some(PieceMark::Selected)
        } else if self.current.as_ref().is_some_and(holds) {
            Some(PieceMark::Current)
        } else {
            self.found
                .first()
                .is_some_and(holds)
                .then_some(PieceMark::Found)
        }
    }
}
