//! The loaded text for a drawing that holds it as lines of its own (a web page): what is loaded, and where a byte is in it.

use crate::bytes::index;
use crate::encoding::{TextEncoding, steps};
use crate::file::Block;
use crate::layout::Layout;
use crate::lines::{break_length, text_of};
use crate::scans::TextMatch;
use crate::selection::{MOST_COPIED, copied};
use crate::viewer::TextViewer;

/// Behind a line; its own line feed, when it has one, is before it.
const LINE_END: char = '\u{2}';
/// Before a line that goes on one of the file.
const GOES_ON: char = '\u{3}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadedBlock {
    pub id: u64,
    /// How many lines of the file begin before it, when that is known.
    pub before: Option<u64>,
}

/// A place in the text of a block: a line of it, and units of UTF-16 in that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub line: usize,
    pub unit: usize,
}

/// The lines of a block, with marks between them that no text has: controls are shown as pictures.
pub fn lines_of(block: &Block, encoding: TextEncoding) -> String {
    let mut text = String::with_capacity(block.bytes.len() + 2 * block.lines.len());
    for line in &block.lines {
        if !line.starts_line {
            text.push(GOES_ON);
        }
        let bytes = block.slice(line.from, line.to);
        text.push_str(&text_of(bytes, encoding));
        if break_length(bytes, encoding) > 0 {
            text.push('\n');
        }
        text.push(LINE_END);
    }
    text
}

/// Where a byte is in a block; its end for one behind it.
pub fn spot_of(block: &Block, encoding: TextEncoding, byte: u64) -> Option<Spot> {
    let line = block.lines.partition_point(|line| line.to <= byte);
    let line = line.min(block.lines.len().checked_sub(1)?);
    let piece = block.lines.get(line)?;
    let before = block.slice(piece.from, byte.clamp(piece.from, piece.to));
    let units = if before.is_ascii() && !encoding.is_utf16() {
        before.len() - break_length(before, encoding)
    } else {
        text_of(before, encoding).encode_utf16().count()
    };
    let unit = units + usize::from(break_length(before, encoding) > 0);
    Some(Spot { line, unit })
}

/// The byte at a place of a block.
pub fn byte_of(block: &Block, encoding: TextEncoding, spot: Spot) -> Option<u64> {
    let piece = block.lines.get(spot.line)?;
    let bytes = block.slice(piece.from, piece.to);
    let content = bytes.len() - break_length(bytes, encoding);
    let mut units = 0;
    for (at, step) in steps(bytes.get(..content)?, encoding) {
        if units >= spot.unit {
            return Some(piece.from + at as u64);
        }
        units += step.character.map_or(1, char::len_utf16);
    }
    // Behind the text of the line, or behind its break too.
    let is_before_break = units >= spot.unit;
    let end = if is_before_break { content } else { bytes.len() };
    Some(piece.from + end as u64)
}

impl<L: Layout> TextViewer<L> {
    pub fn loaded_blocks(&self) -> impl Iterator<Item = LoadedBlock> + '_ {
        self.window.blocks.iter().map(|laid| LoadedBlock {
            id: laid.id,
            before: laid.before.filter(|_| self.numbers.is_on),
        })
    }

    /// How far the view is from the first loaded row, and from the first column.
    pub fn scrolled(&self) -> (f64, f64) {
        (self.window.scrolled(), self.left)
    }

    /// The block with a byte and where it is there; the end of the loaded text for one behind it.
    pub fn spot_of(&self, byte: u64) -> Option<(u64, Spot)> {
        let laid = self.window.block_of(byte.max(self.window.from()))?;
        let spot = spot_of(&laid.block, self.file.encoding, byte)?;
        Some((laid.id, spot))
    }

    pub fn byte_of(&self, block: u64, spot: Spot) -> Option<u64> {
        let laid = self.window.blocks.iter().find(|laid| laid.id == block)?;
        byte_of(&laid.block, self.file.encoding, spot)
    }

    /// The selected bytes.
    pub fn selected(&self) -> Option<(u64, u64)> {
        self.selection.range()
    }

    /// The match gone to, and those near the view: from a view over it to one under it.
    pub fn marked(&self) -> (Option<TextMatch>, &[TextMatch]) {
        let current = self.search.current();
        let found = self.marks.matches();
        let height = self.window.height;
        let from = self.window.byte_at(-height);
        let to = self.window.byte_at(2.0 * height);
        let first = found.partition_point(|each| each.byte + each.bytes <= from);
        let last = found.partition_point(|each| each.byte < to);
        (current, found.get(first..last).unwrap_or_default())
    }

    /// The selected text for a drawing that copies at once; a failure is said beside the status.
    pub fn copied(&mut self) -> Option<String> {
        let (from, to) = self.selection.range()?;
        if to - from > MOST_COPIED {
            self.tell("This is too much to copy at once: up to 2 MiB can be copied.");
            return None;
        }
        if let Some(text) = self.copied_from_blocks(from, to) {
            return Some(text);
        }
        copied(&mut self.file, from, to).ok()
    }

    /// What is shown is here, whether its bytes are still kept or not.
    fn copied_from_blocks(&self, from: u64, to: u64) -> Option<String> {
        if from < self.window.from() || to > self.window.to() {
            return None;
        }
        let mut text = String::with_capacity(index(to - from));
        for laid in &self.window.blocks {
            for line in &laid.block.lines {
                let (low, high) = (from.max(line.from), to.min(line.to));
                if low < high {
                    let bytes = laid.block.slice(low, high);
                    text.push_str(&text_of(bytes, self.file.encoding));
                    if break_length(bytes, self.file.encoding) > 0 {
                        text.push('\n');
                    }
                }
            }
        }
        Some(text)
    }
}
