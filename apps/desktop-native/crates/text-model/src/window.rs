//! The loaded part of a text, and which of it is seen. Heights are those the drawing says. When blocks come and go, the same
//! text stays at the top.

use std::collections::VecDeque;

use crate::encoding::{TextEncoding, has_broken};
use crate::file::Block;
use crate::layout::{Extent, Fit, Laid, Layout};

/// Less than a drawing shows, and more than numbers are rounded by.
const NOTHING: f64 = 1e-6;

#[derive(Debug, Clone)]
pub struct LaidBlock {
    pub id: u64,
    pub block: Block,
    pub extent: Extent,
    /// How many lines of the file begin before it, when that is known.
    pub before: Option<u64>,
    /// Whether some of its bytes are no text.
    pub has_broken: bool,
}

impl LaidBlock {
    pub fn asked(&self, encoding: TextEncoding) -> Laid<'_> {
        Laid {
            id: self.id,
            block: &self.block,
            encoding,
        }
    }
}

#[derive(Debug, Default)]
pub struct TextWindow<L> {
    pub blocks: VecDeque<LaidBlock>,
    pub layout: L,
    encoding: TextEncoding,
    fit: Fit,
    /// How many rows fit.
    pub height: f64,
    /// How far the view is from the top of the first block.
    scrolled: f64,
    /// Where the row at the top begins.
    top: u64,
    last_id: u64,
    /// Bytes the reader selected in the drawing: they stay loaded while there is room.
    pub held: Option<(u64, u64)>,
    /// A finger scrolls: text put over what is seen would stop it.
    pub is_touched: bool,
}

/// What is not seen of the loaded text, in rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub above: f64,
    pub below: f64,
}

impl<L: Layout> TextWindow<L> {
    /// Lays the text out to fit; the row with the byte that was at the top stays there.
    pub fn lay_out(&mut self, encoding: TextEncoding, fit: Fit, height: f64) {
        self.height = height.max(1.0);
        if self.encoding != encoding {
            self.encoding = encoding;
            for laid in &mut self.blocks {
                self.layout.forget(laid.id);
                self.last_id += 1;
                laid.id = self.last_id;
                laid.extent = self.layout.lay(laid.asked(encoding));
            }
            self.scrolled = self.offset_of(self.top).unwrap_or_default();
        }
        if self.fit != fit {
            self.fit = fit;
            self.layout.fit(fit);
            self.lay_again();
        }
        if self.margins().below < 0.0 {
            // Nothing is seen under the end of the text.
            self.scroll_to(f64::INFINITY);
        }
    }

    /// Asks for all sizes again: the drawing has another width or font.
    pub fn lay_again(&mut self) {
        for laid in &mut self.blocks {
            laid.extent = self.layout.extent(laid.asked(self.encoding));
        }
        self.scrolled = self.offset_of(self.top).unwrap_or_default();
    }

    pub fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    /// Lays the text out again when more of the file told how it is decoded.
    pub fn take_encoding(&mut self, encoding: TextEncoding) {
        self.lay_out(encoding, self.fit, self.height);
    }

    /// How many bytes are loaded.
    pub fn loaded(&self) -> u64 {
        self.to() - self.from()
    }

    fn laid(&mut self, block: Block) -> LaidBlock {
        self.last_id += 1;
        let mut laid = LaidBlock {
            id: self.last_id,
            has_broken: has_broken(&block.bytes, self.encoding),
            extent: Extent::default(),
            block,
            before: None,
        };
        laid.extent = self.layout.lay(laid.asked(self.encoding));
        laid
    }

    /// The columns of the widest loaded line, where lines are not wrapped.
    pub fn widest(&self) -> f64 {
        let widths = self.blocks.iter().map(|laid| laid.extent.width);
        widths.fold(0.0, f64::max)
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

    /// How far the view is scrolled from the beginning of what is loaded.
    pub fn scrolled(&self) -> f64 {
        self.scrolled
    }

    /// How high all that is loaded is.
    pub fn total(&self) -> f64 {
        self.blocks.iter().map(|laid| laid.extent.height).sum()
    }

    /// The block that has a byte; the last one for the end of the text.
    pub fn block_of(&self, byte: u64) -> Option<&LaidBlock> {
        let found = self.blocks.iter().find(|laid| byte < laid.block.to);
        found
            .or_else(|| self.blocks.back())
            .filter(|laid| laid.block.from <= byte)
    }

    /// How far a byte's row is from the beginning of what is loaded; the end of the text is under its last row.
    fn offset_of(&self, byte: u64) -> Option<f64> {
        if byte < self.from() {
            return None;
        }
        let mut before = 0.0;
        for laid in &self.blocks {
            if byte < laid.block.to {
                return Some(before + self.layout.top_of(laid.asked(self.encoding), byte));
            }
            before += laid.extent.height;
        }
        (!self.blocks.is_empty()).then_some(before)
    }

    /// The block at so many rows from the beginning, and how far under its top that is.
    pub fn block_at(&self, mut offset: f64) -> Option<(usize, f64)> {
        for (at, laid) in self.blocks.iter().enumerate() {
            if offset < laid.extent.height {
                return Some((at, offset));
            }
            offset -= laid.extent.height;
        }
        None
    }

    pub fn margins(&self) -> Margins {
        Margins {
            above: self.scrolled,
            below: self.total() - self.scrolled - self.height,
        }
    }

    pub fn scroll_to(&mut self, scrolled: f64) {
        let most = (self.total() - self.height).max(0.0);
        self.scrolled = scrolled.clamp(0.0, most);
        if !self.blocks.is_empty() {
            self.top = self.byte_at(0.0);
        }
    }

    pub fn scroll_by(&mut self, by: f64) {
        self.scroll_to(self.scrolled + by);
    }

    /// How far under the top the row with `byte` begins; the end of the text is under its last row.
    pub fn below_top(&self, byte: u64) -> Option<f64> {
        Some(self.offset_of(byte)? - self.scrolled)
    }

    /// Scrolls so that the row with `byte` is so many rows under the top.
    pub fn show_at(&mut self, byte: u64, under: f64) {
        if let Some(offset) = self.offset_of(byte) {
            self.scroll_to(offset - under);
        }
    }

    /// The first byte of the row that is so far under the top; the end of the text behind the last one.
    pub fn byte_at(&self, under: f64) -> u64 {
        // A row that is out of sight but for a rounding error is.
        let offset = (self.scrolled + under + NOTHING).max(0.0);
        let found = self.block_at(offset).and_then(|(at, under)| {
            let laid = self.blocks.get(at)?.asked(self.encoding);
            Some(self.layout.row_at(laid, under))
        });
        found.unwrap_or(self.to())
    }

    /// How much of a block that is not shown yet will be over the row with `byte`, and how much from there on.
    pub fn measure(&mut self, block: Block, byte: u64) -> (LaidBlock, f64, f64) {
        let laid = self.laid(block);
        let height = laid.extent.height;
        let over = if byte <= laid.block.from {
            0.0
        } else if byte >= laid.block.to {
            height
        } else {
            self.layout.top_of(laid.asked(self.encoding), byte)
        };
        (laid, over, height - over)
    }

    /// Lets go blocks that are not shown.
    pub fn forget(&mut self, blocks: impl IntoIterator<Item = LaidBlock>) {
        for laid in blocks {
            self.layout.forget(laid.id);
        }
    }

    /// Shows other blocks, with the row of `byte` so far under the top.
    pub fn replace(&mut self, blocks: VecDeque<LaidBlock>, byte: u64, under: f64) {
        let old = std::mem::replace(&mut self.blocks, blocks);
        self.forget(old);
        (self.scrolled, self.top) = (0.0, self.from());
        self.show_at(byte, under);
        // Kept to the byte when it is at the top.
        if byte < self.to() && self.below_top(byte).is_some_and(|below| below.abs() < 0.01) {
            self.top = byte;
        }
    }

    pub fn append(&mut self, block: Block) {
        let laid = self.laid(block);
        self.blocks.push_back(laid);
    }

    pub fn prepend(&mut self, block: Block) {
        let laid = self.laid(block);
        self.scrolled += laid.extent.height;
        self.blocks.push_front(laid);
    }

    pub fn replace_last(&mut self, block: Block) {
        let old = self.blocks.pop_back();
        let before = old.as_ref().and_then(|laid| laid.before);
        self.forget(old);
        self.append(block);
        if let Some(last) = self.blocks.back_mut() {
            last.before = before;
        }
    }

    pub fn drop_first(&mut self) {
        let old = self.blocks.pop_front();
        self.scrolled -= old.as_ref().map_or(0.0, |laid| laid.extent.height);
        self.forget(old);
    }

    pub fn drop_last(&mut self) {
        let old = self.blocks.pop_back();
        self.forget(old);
    }
}

/// So many rows or columns that a number of them is exact.
#[expect(
    clippy::cast_precision_loss,
    reason = "far fewer are loaded than a number has places for"
)]
pub const fn rows(count: usize) -> f64 {
    count as f64
}
