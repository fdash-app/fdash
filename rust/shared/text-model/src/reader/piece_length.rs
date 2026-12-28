//! From which length on a line of the file is cut into pieces, and how large a block of such pieces is.

use std::num::NonZeroUsize;

/// The most a block has, unless a longer line is shown as one.
pub(super) const BLOCK_BYTES: u64 = 64 * 1024;

/// The most bytes of a line shown as one, unless somebody chose more; a longer one is cut into pieces.
const USUAL: usize = 2 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PieceLength(usize);

impl Default for PieceLength {
    fn default() -> Self {
        Self::of(None)
    }
}

impl PieceLength {
    /// The length that was chosen, or the usual one.
    pub(super) fn of(chosen: Option<NonZeroUsize>) -> Self {
        Self(chosen.map_or(USUAL, NonZeroUsize::get))
    }

    pub(super) fn bytes(self) -> usize {
        self.0
    }

    /// The most of a block: whole pieces, so that the end of a block cuts a long line where it is cut anyway.
    pub(super) fn block_bytes(self) -> u64 {
        let piece = self.0 as u64;
        if piece < BLOCK_BYTES {
            BLOCK_BYTES - BLOCK_BYTES % piece
        } else {
            piece
        }
    }
}
