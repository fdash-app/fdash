//! The rows of a text that are seen, as pieces of one look each: what is selected, found or gone to is marked.

use crate::scans::TextMatch;
use crate::show::TextFrame;
use crate::sizes::Sizes;
use crate::viewer::TextViewer;
use crate::grid::whole;
use crate::grid::wrap::cells;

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
    pub frame: TextFrame,
    /// Which part of the first row is scrolled out of sight.
    pub hidden: f64,
    /// Which part of the first column is.
    pub hidden_across: f64,
    pub rows: Vec<TextRowView>,
}

impl TextViewer {
    pub fn body(&self, sizes: Sizes) -> TextBody {
        TextBody {
            frame: self.frame(sizes),
            hidden: self.window.scrolled().fract(),
            hidden_across: self.left.fract(),
            rows: self.shown_rows(),
        }
    }

    fn shown_rows(&self) -> Vec<TextRowView> {
        let Some((mut block, under)) = self.window.block_at(self.window.scrolled()) else {
            return Vec::new();
        };
        let mut row = whole(under);
        let mut seen = Vec::new();
        let mut height = -under.fract();
        while height < self.window.height
            && let Some(laid) = self.window.blocks.get(block)
        {
            let divided = self.window.layout.rows(laid.id);
            let begun = divided.iter().take(row).filter(|row| row.starts_line);
            let mut line = laid.before.map(|before| before + begun.count() as u64);
            for drawn in divided.iter().skip(row) {
                if height >= self.window.height {
                    break;
                }
                let is_numbered = self.numbers.is_on && drawn.starts_line;
                line = line.map(|line| line + u64::from(drawn.starts_line));
                seen.push(TextRowView {
                    number: line.filter(|_| is_numbered).map(|line| line.to_string()),
                    pieces: self.pieces(drawn.place(&laid.block), drawn.bytes_in(&laid.block)),
                });
                height += 1.0;
            }
            (block, row) = (block + 1, 0);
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
        for cell in cells(bytes, self.file.encoding) {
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
        self.selection.range().is_some_and(is_selected) && {
            let laid = self.window.block_of(at);
            // Else the next row goes on with the same line.
            laid.is_none_or(|laid| {
                let rows = self.window.layout.rows(laid.id);
                rows.iter().all(|row| row.place(&laid.block) != at)
            })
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
    fn new(viewer: &'a TextViewer, begins: u64) -> Self {
        let found = viewer.marks.matches();
        let behind = found.partition_point(|found| found.byte + found.bytes <= begins);
        Self {
            selected: viewer.selection.range(),
            current: viewer.search.current(),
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
