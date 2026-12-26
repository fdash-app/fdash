//! The loaded part of a text as rows, and which of them are seen. Heights are counted in rows, so nothing has to be
//! drawn to know where a byte is. When blocks come and go, the same text stays at the top.

use std::collections::VecDeque;

use crate::encoding::{TextEncoding, has_broken};
use crate::file::Block;
use crate::measure::Judge;
use crate::wrap::{Row, columns_of, rows_of};

/// A block as rows.
#[derive(Debug, Clone)]
pub struct LaidBlock {
    /// Another one after its rows changed.
    pub id: u64,
    pub block: Block,
    pub rows: Vec<Row>,
    /// How many lines of the file begin before it, when that is known.
    pub before: Option<u64>,
    /// Whether some of its bytes are no text.
    pub has_broken: bool,
}

impl LaidBlock {
    /// Where a row begins in the file.
    pub fn place(&self, row: usize) -> u64 {
        let row = self.rows.get(row);
        row.map_or(self.block.to, |row| self.block.from + u64::from(row.from))
    }

    pub fn bytes_of(&self, row: Row) -> &[u8] {
        let from = self.block.from;
        self.block
            .slice(from + u64::from(row.from), from + u64::from(row.to))
    }
}

/// A row by its block and its number in it.
pub type RowAt = (usize, usize);

#[derive(Debug, Default)]
pub struct TextWindow {
    pub blocks: VecDeque<LaidBlock>,
    encoding: TextEncoding,
    columns: Option<usize>,
    /// How many rows fit.
    pub height: f64,
    /// Where the row at the top begins, and which part of it is scrolled out of sight.
    top: u64,
    hidden: f64,
    /// The columns of the widest row that was loaded, where rows are not wrapped.
    pub widest: usize,
    judge: Judge,
    last_id: u64,
    /// Bytes the reader selected in the drawing: they stay loaded while there is room.
    pub held: Option<(u64, u64)>,
    /// A finger scrolls: text put over what is seen would stop it.
    pub is_touched: bool,
}

/// What is not seen of the loaded rows, in rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub above: f64,
    pub below: f64,
}

impl TextWindow {
    /// Lays the text out for another width; the row with the byte that was at the top stays there.
    pub fn lay_out(&mut self, encoding: TextEncoding, columns: Option<usize>, height: f64) {
        self.height = height.max(1.0);
        if self.columns != columns || self.encoding != encoding {
            self.columns = columns;
            self.encoding = encoding;
            self.lay_again();
        }
        self.keep_inside();
    }

    fn lay_again(&mut self) {
        for laid in &mut self.blocks {
            let judge = self.judge.0.as_ref();
            laid.rows = rows_of(&laid.block, self.encoding, self.columns, judge);
            self.last_id += 1;
            laid.id = self.last_id;
        }
        self.hidden = 0.0;
        self.widen();
    }

    /// Asks another one how wide text is, or the same one again whose fonts changed.
    pub fn measure_by(&mut self, judge: Judge) {
        self.judge = judge;
        self.lay_again();
    }

    pub fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    /// Lays the text out again when more of the file told how it is decoded.
    pub fn take_encoding(&mut self, encoding: TextEncoding) {
        self.lay_out(encoding, self.columns, self.height);
    }

    /// How many bytes are loaded.
    pub fn loaded(&self) -> u64 {
        self.to() - self.from()
    }

    fn laid(&mut self, block: Block) -> LaidBlock {
        self.last_id += 1;
        LaidBlock {
            id: self.last_id,
            rows: rows_of(&block, self.encoding, self.columns, self.judge.0.as_ref()),
            has_broken: has_broken(&block.bytes, self.encoding),
            block,
            before: None,
        }
    }

    pub fn widest(&self) -> usize {
        self.widest
    }

    fn widen(&mut self) {
        let widest = self.blocks.iter().map(|laid| self.widest_of(laid)).max();
        self.widest = widest.unwrap_or_default();
    }

    /// Counted only where rows are not wrapped: the others all fit.
    fn widest_of(&self, laid: &LaidBlock) -> usize {
        if self.columns.is_some() {
            return 0;
        }
        let rows = laid.rows.iter();
        let columns = rows.map(|row| columns_of(laid.bytes_of(*row), self.encoding));
        columns.max().unwrap_or_default()
    }

    pub fn has_broken(&self) -> bool {
        self.blocks.iter().any(|laid| laid.has_broken)
    }

    pub fn from(&self) -> u64 {
        self.blocks.front().map_or(0, |laid| laid.block.from)
    }

    pub fn to(&self) -> u64 {
        self.blocks.back().map_or(0, |laid| laid.block.to)
    }

    /// The first byte that is seen.
    pub fn top(&self) -> u64 {
        self.top
    }

    /// Which part of the row at the top is scrolled out of sight.
    pub fn hidden(&self) -> f64 {
        self.hidden
    }

    /// The row that has a byte; the last one for the end of the text.
    pub fn row_of(&self, byte: u64) -> Option<RowAt> {
        let blocks = self.blocks.iter();
        let behind = blocks.take_while(|laid| laid.block.to <= byte).count();
        let at = behind.min(self.blocks.len().checked_sub(1)?);
        let laid = self.blocks.get(at)?;
        let within = byte.checked_sub(laid.block.from)?;
        let rows = laid
            .rows
            .partition_point(|row| u64::from(row.from) <= within);
        Some((at, rows.saturating_sub(1)))
    }

    fn rows_before(&self, (block, row): RowAt) -> usize {
        let before = self.blocks.iter().take(block);
        before.map(|laid| laid.rows.len()).sum::<usize>() + row
    }

    pub fn row_count(&self) -> usize {
        self.blocks.iter().map(|laid| laid.rows.len()).sum()
    }

    pub fn row_at(&self, mut number: usize) -> Option<RowAt> {
        for (at, laid) in self.blocks.iter().enumerate() {
            if number < laid.rows.len() {
                return Some((at, number));
            }
            number -= laid.rows.len();
        }
        None
    }

    /// How far the view is scrolled from the first loaded row.
    pub fn scrolled(&self) -> f64 {
        let row = self.row_of(self.top).map(|at| self.rows_before(at));
        rows(row.unwrap_or_default()) + self.hidden
    }

    pub fn margins(&self) -> Margins {
        let above = self.scrolled();
        Margins {
            above,
            below: rows(self.row_count()) - above - self.height,
        }
    }

    pub fn scroll_to(&mut self, scrolled: f64) {
        let most = (rows(self.row_count()) - self.height).max(0.0);
        let scrolled = scrolled.clamp(0.0, most);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "between 0 and the number of rows"
        )]
        let number = scrolled as usize;
        if let Some((block, row)) = self.row_at(number)
            && let Some(laid) = self.blocks.get(block)
        {
            self.top = laid.place(row);
            self.hidden = scrolled - rows(number);
        }
    }

    pub fn scroll_by(&mut self, by: f64) {
        self.scroll_to(self.scrolled() + by);
    }

    /// Nothing is seen under the end of the text.
    fn keep_inside(&mut self) {
        if self.margins().below < 0.0 {
            self.scroll_to(f64::INFINITY);
        }
    }

    /// How far under the top the row with `byte` begins; the end of the text is under its last row.
    pub fn below_top(&self, byte: u64) -> Option<f64> {
        if self.blocks.is_empty() || byte < self.from() {
            return None;
        }
        let row = if byte >= self.to() {
            self.row_count()
        } else {
            self.rows_before(self.row_of(byte)?)
        };
        Some(rows(row) - self.scrolled())
    }

    /// Scrolls so that the row with `byte` is so many rows under the top.
    pub fn show_at(&mut self, byte: u64, under: f64) {
        if let Some(below) = self.below_top(byte) {
            self.scroll_by(below - under);
        }
    }

    /// The first byte of the row that is so far under the top; the end of the text behind the last one.
    pub fn byte_at(&self, under: f64) -> u64 {
        // A row that is out of sight but for a rounding error is.
        let number = (self.scrolled() + under + 1e-6).floor().max(0.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "never below zero, and compared with the number of rows"
        )]
        let row = self.row_at(number as usize);
        let place = row.and_then(|(block, row)| Some(self.blocks.get(block)?.place(row)));
        place.unwrap_or(self.to())
    }

    /// How many rows of a block that is not shown yet will be over the row with `byte`, and how many from there on.
    pub fn measure(&mut self, block: Block, byte: u64) -> (LaidBlock, f64, f64) {
        let laid = self.laid(block);
        let count = laid.rows.len();
        let over = if byte <= laid.block.from {
            0
        } else if byte >= laid.block.to {
            count
        } else {
            let within = byte - laid.block.from;
            let behind = laid
                .rows
                .partition_point(|row| u64::from(row.from) <= within);
            behind.saturating_sub(1)
        };
        (laid, rows(over), rows(count - over))
    }

    /// Shows other blocks, with the row of `byte` so far under the top.
    pub fn replace(&mut self, blocks: VecDeque<LaidBlock>, byte: u64, under: f64) {
        self.blocks = blocks;
        self.widen();
        self.top = self.from();
        self.hidden = 0.0;
        self.show_at(byte, under);
        // Kept to the byte when it is at the top.
        if let (Some(at), Some(top)) = (self.row_of(byte), self.row_of(self.top))
            && at == top
            && byte < self.to()
        {
            self.top = byte;
        }
    }

    pub fn append(&mut self, block: Block) {
        let laid = self.laid(block);
        self.widest = self.widest.max(self.widest_of(&laid));
        self.blocks.push_back(laid);
    }

    pub fn prepend(&mut self, block: Block) {
        let laid = self.laid(block);
        self.widest = self.widest.max(self.widest_of(&laid));
        self.blocks.push_front(laid);
    }

    pub fn replace_last(&mut self, block: Block) {
        let before = self.blocks.pop_back().and_then(|laid| laid.before);
        self.append(block);
        if let Some(last) = self.blocks.back_mut() {
            last.before = before;
        }
    }
}

/// So many rows that a number of them is exact.
#[expect(
    clippy::cast_precision_loss,
    reason = "far fewer rows are loaded than a number has places for"
)]
pub const fn rows(count: usize) -> f64 {
    count as f64
}
