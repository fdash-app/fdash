//! The loaded text for a drawing that holds it as lines of its own (a web page): what is loaded, and where a byte is in it.

use crate::bytes::index;
use crate::encoding::steps;
use crate::lines::text_of;
use crate::measure::{Judge, Measure};
use crate::scans::TextMatch;
use crate::selection::{MOST_COPIED, copied};
use crate::viewer::TextViewer;
use crate::window::LaidBlock;

/// Behind a row that is not the last one of its line.
const ROW_END: char = '\u{1}';
/// Behind a line; its own line feed, when it has one, is before it.
const LINE_END: char = '\u{2}';
/// Before a line that goes on one of the file.
const GOES_ON: char = '\u{3}';

/// A loaded block, whose text is asked for once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadedBlock {
    pub id: u64,
    pub rows: usize,
    /// How many lines of the file begin before it, when that is known.
    pub before: Option<u64>,
}

/// A place in the loaded text: a block, a line of it, and units of UTF-16 in that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub block: u64,
    pub line: usize,
    pub unit: usize,
}

impl TextViewer {
    pub fn measure_by(&mut self, judge: Box<dyn Measure>) {
        self.window.measure_by(Judge(judge));
    }

    pub fn loaded_blocks(&self) -> impl Iterator<Item = LoadedBlock> + '_ {
        self.window.blocks.iter().map(|laid| LoadedBlock {
            id: laid.id,
            rows: laid.rows.len(),
            before: laid.before.filter(|_| self.numbers.is_on),
        })
    }

    /// How far the view is from the first loaded row, and from the first column.
    pub fn scrolled(&self) -> (f64, f64) {
        (self.window.scrolled(), self.left)
    }

    /// The columns of the widest loaded line, where lines are not wrapped.
    pub fn widest(&self) -> usize {
        self.window.widest()
    }

    /// The lines of a block, with marks between them that no text has: controls are shown as pictures.
    pub fn text_of_block(&self, id: u64) -> Option<String> {
        let laid = self.window.blocks.iter().find(|laid| laid.id == id)?;
        let mut text = String::with_capacity(laid.block.bytes.len() + 2 * laid.rows.len());
        let mut rows = laid.rows.iter().peekable();
        for line in &laid.block.lines {
            if !line.starts_line {
                text.push(GOES_ON);
            }
            let to = line.to - laid.block.from;
            let mut is_first = true;
            while let Some(row) = rows.next_if(|row| u64::from(row.from) < to) {
                if !std::mem::take(&mut is_first) {
                    text.push(ROW_END);
                }
                text.push_str(&text_of(laid.bytes_of(*row), self.file.encoding));
            }
            let bytes = laid.block.slice(line.from, line.to);
            if crate::lines::break_length(bytes, self.file.encoding) > 0 {
                text.push('\n');
            }
            text.push(LINE_END);
        }
        Some(text)
    }

    /// Where a byte is; the end of the loaded text for one behind it.
    pub fn spot_of(&self, byte: u64) -> Option<Spot> {
        let last = self.window.blocks.back()?;
        let byte = byte.max(self.window.from());
        let laid = self.window.blocks.iter().find(|laid| byte < laid.block.to);
        let laid = laid.unwrap_or(last);
        let lines = &laid.block.lines;
        let line = lines.partition_point(|line| line.to <= byte);
        let line = line.min(lines.len().checked_sub(1)?);
        let piece = lines.get(line)?;
        let before = laid.block.slice(piece.from, byte.min(piece.to));
        Some(Spot {
            block: laid.id,
            line,
            unit: self.units_of(before),
        })
    }

    fn units_of(&self, bytes: &[u8]) -> usize {
        text_of(bytes, self.file.encoding).encode_utf16().count()
            + usize::from(crate::lines::break_length(bytes, self.file.encoding) > 0)
    }

    /// The byte at a place.
    pub fn byte_of(&self, spot: Spot) -> Option<u64> {
        let is_it = |laid: &&LaidBlock| laid.id == spot.block;
        let laid = self.window.blocks.iter().find(is_it)?;
        let piece = laid.block.lines.get(spot.line)?;
        let bytes = laid.block.slice(piece.from, piece.to);
        let content = bytes.len() - crate::lines::break_length(bytes, self.file.encoding);
        let mut units = 0;
        for (at, step) in steps(bytes.get(..content)?, self.file.encoding) {
            if units >= spot.unit {
                return Some(piece.from + at as u64);
            }
            units += step.character.map_or(1, char::len_utf16);
        }
        // Behind the text of the line, or behind its break too.
        let end = if units >= spot.unit {
            content
        } else {
            bytes.len()
        };
        Some(piece.from + end as u64)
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
                    if crate::lines::break_length(bytes, self.file.encoding) > 0 {
                        text.push('\n');
                    }
                }
            }
        }
        Some(text)
    }
}
