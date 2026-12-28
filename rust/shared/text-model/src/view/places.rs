//! The loaded text for a drawing that holds it as lines of its own (a web page): what is loaded, and where a byte is in it.

use super::loaded::LoadedBlock;
use super::selection::{MOST_COPIED, copied};
use super::{OpenView, TextView};
use crate::reader::{
    Block, TextEncoding, TextMatch, TextReader, break_length, index, steps, text_of,
};

/// Behind a line; its own line feed, when it has one, is before it.
const LINE_END: char = '\u{2}';
/// Before a line that goes on one of the file.
const GOES_ON: char = '\u{3}';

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
fn spot_of(block: &Block, encoding: TextEncoding, byte: u64) -> Option<Spot> {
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
fn byte_of(block: &Block, encoding: TextEncoding, spot: Spot) -> Option<u64> {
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
    let end = if is_before_break {
        content
    } else {
        bytes.len()
    };
    Some(piece.from + end as u64)
}

/// What came of copying what is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copied {
    /// Nothing is selected.
    Nothing,
    TooMuch,
    /// Its bytes have to be read first.
    NotYet,
    Text(String),
}

impl TextView {
    pub fn blocks(&self) -> impl Iterator<Item = &LoadedBlock> {
        self.loaded.blocks.iter()
    }

    /// Whether the first loaded line is the first of the text.
    pub(crate) fn has_beginning(&self, reader: &TextReader) -> bool {
        self.loaded.from() <= reader.start()
    }

    /// How many lines of the file begin before a block, when numbers are shown and it is known.
    pub fn lines_before(&self, block: &LoadedBlock) -> Option<u64> {
        block.before.filter(|_| self.numbers.is_on)
    }

    /// The lines of a block, for a drawing that has another text of it.
    pub fn lines_of(&self, id: u64) -> Option<String> {
        let found = self.blocks().find(|loaded| loaded.id == id)?;
        Some(lines_of(&found.block, self.encoding()))
    }

    /// The block with a byte and where it is there; the end of the loaded text for one behind it.
    pub fn spot_of(&self, byte: u64) -> Option<(u64, Spot)> {
        let loaded = self.loaded.block_of(byte.max(self.loaded.from()))?;
        let spot = spot_of(&loaded.block, self.encoding(), byte)?;
        Some((loaded.id, spot))
    }

    pub fn byte_of(&self, block: u64, spot: Spot) -> Option<u64> {
        let loaded = self.blocks().find(|loaded| loaded.id == block)?;
        byte_of(&loaded.block, self.encoding(), spot)
    }

    pub fn select(&mut self, range: Option<(u64, u64)>) {
        match range {
            Some((from, to)) => self.selection.set(from, to),
            None => self.selection.clear(),
        }
        self.loaded.held = self.selection.range();
    }

    /// Selects the match gone to, so that it can be copied and is still seen once the search ends.
    pub fn select_found(&mut self) {
        if let Some(found) = self.found() {
            self.selection.set(found.byte, found.byte + found.bytes);
        }
    }

    /// The selected bytes.
    pub fn selected(&self) -> Option<(u64, u64)> {
        self.selection.range()
    }

    /// The match gone to, and those near the view: from a view over it to one under it.
    pub fn marked(&self) -> (Option<TextMatch>, &[TextMatch]) {
        let found = self.marks.matches();
        let (from, to) = self.loaded.around(1);
        let first = found.partition_point(|each| each.byte + each.bytes <= from);
        let last = found.partition_point(|each| each.byte < to);
        (self.found(), found.get(first..last).unwrap_or_default())
    }

    /// Has what is selected read, for [`Self::take_copied`]; `false` when it is too much.
    pub fn copy(&mut self) -> bool {
        let range = self.selection.range();
        let is_too_much = range.is_some_and(|(from, to)| to - from > MOST_COPIED);
        self.copying.start(range.filter(|_| !is_too_much));
        !is_too_much
    }

    pub fn take_copied(&mut self) -> Option<String> {
        self.copying.take()
    }

    /// What is shown is here, whether its bytes are still kept or not.
    fn copied_from_blocks(&self, from: u64, to: u64) -> Option<String> {
        if from < self.loaded.from() || to > self.loaded.to() {
            return None;
        }
        let encoding = self.encoding();
        let mut text = String::with_capacity(index(to - from));
        for loaded in &self.loaded.blocks {
            for line in &loaded.block.lines {
                let (low, high) = (from.max(line.from), to.min(line.to));
                if low < high {
                    let bytes = loaded.block.slice(low, high);
                    text.push_str(&text_of(bytes, encoding));
                    if break_length(bytes, encoding) > 0 {
                        text.push('\n');
                    }
                }
            }
        }
        Some(text)
    }
}

impl OpenView<'_> {
    /// The selected text for a drawing that copies at once.
    pub fn copied(&mut self) -> Copied {
        let Some((from, to)) = self.view.selection.range() else {
            return Copied::Nothing;
        };
        if to - from > MOST_COPIED {
            return Copied::TooMuch;
        }
        let shown = self.view.copied_from_blocks(from, to);
        let text = shown.or_else(|| copied(&mut self.reader.file, from, to).ok());
        text.map_or(Copied::NotYet, Copied::Text)
    }
}
