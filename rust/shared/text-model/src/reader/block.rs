//! Some lines of a text with their bytes, as they are read together.

use super::bytes::index;
use super::charset::Charset;
use super::lines::{Edge, Piece, break_before};

/// Some lines that are shown and let go together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub from: u64,
    pub to: u64,
    pub lines: Vec<Piece>,
    /// Its last line has no end yet: the file ended there when it was read.
    pub is_open: bool,
    /// From `from` to `to`.
    pub bytes: Vec<u8>,
}

impl Block {
    /// Where it begins, to read it again.
    pub fn edge(&self) -> Edge {
        Edge {
            at: self.from,
            starts_line: self.lines.first().is_none_or(|line| line.starts_line),
        }
    }

    /// What comes behind it.
    pub fn behind(&self, charset: &Charset) -> Edge {
        let end = self.bytes.len();
        Edge {
            at: self.to,
            starts_line: break_before(&self.bytes, end, charset) == Some(end),
        }
    }

    /// How many lines of the file begin in it.
    pub fn beginning(&self) -> u64 {
        self.lines.iter().filter(|line| line.starts_line).count() as u64
    }

    pub fn slice(&self, from: u64, to: u64) -> &[u8] {
        let within = |at: u64| index(at.saturating_sub(self.from)).min(self.bytes.len());
        self.bytes.get(within(from)..within(to)).unwrap_or_default()
    }
}
