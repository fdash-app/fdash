//! What the text's logic asks of the drawing: how high a block is and where a byte is in it. How lines are divided into rows
//! is known to the drawing alone.

use std::fmt;

use crate::encoding::TextEncoding;
use crate::file::Block;
use crate::viewer::TextViewer;

/// What the lines have to fit into. Columns are as wide as a digit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fit {
    pub wraps: bool,
    /// The columns of the text, and of the numbers beside it.
    pub columns: usize,
    pub numbers: usize,
}

/// How large a block is: its height in rows as high as those of plain text, and the columns of its widest line, which count
/// only where lines are not wrapped.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extent {
    pub height: f64,
    pub width: f64,
}

/// A block as the drawing is asked about it. The number is its own as long as its text is the same.
#[derive(Debug, Clone, Copy)]
pub struct Laid<'a> {
    pub id: u64,
    pub block: &'a Block,
    pub encoding: TextEncoding,
}

/// Where a finger or the mouse is: rows and columns from the first ones that are seen.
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

pub trait Layout: fmt::Debug + Default {
    /// How many blocks are laid out between two answers to the user.
    const AT_ONCE: usize;

    /// From now on lines are laid out for this; blocks that are laid out already are asked for again.
    fn fit(&mut self, fit: Fit);

    /// Lays out a new block.
    fn lay(&mut self, laid: Laid) -> Extent;

    /// A block that is laid out, after what it has to fit into changed.
    fn extent(&mut self, laid: Laid) -> Extent;

    fn forget(&mut self, id: u64);

    /// Where the row begins, as a byte of the file, that is so far under the top of a block.
    fn row_at(&self, laid: Laid, under: f64) -> u64;

    /// How far under the top of its block the row with a byte is.
    fn top_of(&self, laid: Laid, byte: u64) -> f64;

    /// How many columns of its line are before a byte.
    fn left_of(&self, laid: Laid, byte: u64) -> f64;

    /// The user points at the text. A drawing that selects by itself has nothing to do here.
    fn pointed(_text: &mut TextViewer<Self>, _act: PointerAct) {}

    /// The pointer may be held past the edge, where the text moves.
    fn pull(_text: &mut TextViewer<Self>) {}

    /// When [`Self::pull`] has something to do.
    fn pull_due(&self) -> Option<u64> {
        None
    }
}
