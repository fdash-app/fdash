//! The text of a file from any place on: which bytes are read for it, how they are decoded and where its lines begin.

use super::bytes::{FileBytes, PART_BYTES, index};
use super::encoding::{TextEncoding, character_start};
use super::lines::{
    Edge, PIECE_BYTES, Piece, break_after, break_before, count_breaks, lines_from, looks_binary,
};
use super::ranges::{Missing, News, RangeAnswer};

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
    pub fn behind(&self, encoding: TextEncoding) -> Edge {
        let end = self.bytes.len();
        Edge {
            at: self.to,
            starts_line: break_before(&self.bytes, end, encoding) == Some(end),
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

/// The most a block has.
pub(crate) const BLOCK_BYTES: u64 = 64 * 1024;
pub(crate) const BLOCK_LINES: usize = 1000;
/// So many lines are enough for the first paint of most windows; what is missing of a higher one follows at once.
pub(crate) const FIRST_LINES: usize = 150;
/// All of a file up to this size tells its encoding.
const SMALL_BYTES: u64 = 2 * 1024 * 1024;
/// One with more lines takes too long to lay out whole, whatever its size.
const SMALL_LINES: usize = 20_000;
/// How much of its start tells whether a file is binary.
const START_BYTES: u64 = 8192;

/// How far it was found out how a file is decoded. That holds for all who look at it, until it is another file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Decoding {
    /// It has to be opened.
    #[default]
    Unknown,
    /// The first part of a small file is only ASCII, which reads the same in every encoding without a mark. All else of
    /// it waits until the whole file is here.
    Begun,
    /// Only ASCII was read of a large file so far: what is read later may tell it.
    Assumed,
    /// Bytes over 127 or a mark told it, or all of a small file.
    Told,
}

#[derive(Debug, Default)]
pub struct TextFile {
    pub bytes: FileBytes,
    pub encoding: TextEncoding,
    decoding: Decoding,
    pub is_binary: bool,
    is_small: bool,
    /// It is no file but a text from memory, which is text whatever characters it has.
    is_own: bool,
    /// Behind the byte order mark.
    pub start: u64,
}

impl TextFile {
    /// A text from memory.
    pub fn own() -> Self {
        Self {
            is_own: true,
            ..Self::default()
        }
    }

    /// It is another text now, whatever its size: nothing that was read of it holds.
    pub fn replace(&mut self) {
        self.bytes.forget();
        self.decoding = Decoding::Unknown;
    }

    pub fn end(&self) -> u64 {
        self.bytes.size()
    }

    /// Whether it is small enough to be laid out whole; one that grows ends to be.
    pub fn is_small(&self) -> bool {
        self.is_small && self.end() <= SMALL_BYTES
    }

    /// Whether the rest of a small file may still tell another encoding than its first part.
    pub(crate) fn is_begun(&self) -> bool {
        self.decoding == Decoding::Begun
    }

    /// Takes the answer to a question.
    pub fn take(&mut self, id: u64, answer: RangeAnswer) -> News {
        let news = self.bytes.take(id, answer);
        if news == News::Replaced {
            self.decoding = Decoding::Unknown;
        }
        news
    }

    /// Finds out what is needed to show the file around the byte `at`: its size, and how it is decoded. Who opens it
    /// after others takes what they found out.
    pub fn open(&mut self, at: u64) -> Result<(), Missing> {
        if self.decoding != Decoding::Unknown {
            return Ok(());
        }
        // The end, wherever it will be, is read once the size is known.
        let near = if at > START_BYTES && at < u64::MAX {
            at.saturating_sub(BLOCK_BYTES)
        } else {
            0
        };
        // Both at once, so that a place deep in the file takes no longer than its beginning.
        let start = self.bytes.read_start(START_BYTES);
        let around = self.bytes.read(near, near + 2 * BLOCK_BYTES);
        let (start, around) = (start?, around?);
        let mark = TextEncoding::of_mark(&start);
        let whole = self.whole();
        let begins = whole.is_err() && mark.is_none() && near + 2 * BLOCK_BYTES <= PART_BYTES;
        if !(begins && self.begin()?) {
            self.learn(mark, whole?);
        }
        self.is_binary = !self.is_own
            && mark.is_none_or(|(encoding, _)| encoding == TextEncoding::Utf8)
            && looks_binary(&start);
        self.start = mark.map_or(0, |(_, bytes)| bytes as u64);
        self.decide(&around);
        self.decide(&start);
        Ok(())
    }

    /// All of a small file; nothing of a large one, which is never read whole.
    fn whole(&mut self) -> Result<Option<Vec<u8>>, Missing> {
        let is_large = self.end() > SMALL_BYTES;
        (!is_large)
            .then(|| self.bytes.read(0, self.end()))
            .transpose()
    }

    /// Whether the text can be shown from its first part while the rest is on its way.
    fn begin(&mut self) -> Result<bool, Missing> {
        let first = self.bytes.read(0, PART_BYTES)?;
        let begins = first.is_ascii();
        if begins {
            (self.encoding, self.decoding) = (TextEncoding::Utf8, Decoding::Begun);
            // As if the rest had as many lines; seldom the whole file corrects it.
            let lines = count_breaks(&first, TextEncoding::Utf8) as u64 * self.end() / PART_BYTES;
            self.is_small = lines <= SMALL_LINES as u64;
        }
        Ok(begins)
    }

    /// Takes what a mark, or else all of a small file tells.
    fn learn(&mut self, mark: Option<(TextEncoding, usize)>, whole: Option<Vec<u8>>) {
        // Its bytes tell the encoding of a binary file too: text with many controls keeps its accents.
        (self.encoding, self.decoding) = match (mark, &whole) {
            (Some((encoding, _)), _) => (encoding, Decoding::Told),
            (None, Some(whole)) => (TextEncoding::of_whole(whole), Decoding::Told),
            (None, None) => (TextEncoding::Utf8, Decoding::Assumed),
        };
        self.is_small =
            whole.is_some_and(|whole| count_breaks(&whole, self.encoding) <= SMALL_LINES);
    }

    /// Learns from the whole of a small file that was begun, once it is here.
    pub(crate) fn finish(&mut self) -> Result<(), Missing> {
        if self.decoding == Decoding::Begun {
            let whole = self.whole()?;
            self.learn(None, whole);
        }
        Ok(())
    }

    /// Before bytes up to `to` are read as text: behind the first part of a small file they need all of it.
    fn reach(&mut self, to: u64) -> Result<(), Missing> {
        if to > PART_BYTES {
            self.finish()?;
        }
        Ok(())
    }

    /// The line at the byte `at`, or in a very long line the piece of it.
    pub fn edge_at(&mut self, at: u64) -> Result<Edge, Missing> {
        let place = at.min(self.end()).max(self.start);
        self.reach(place + 4)?;
        let nearest = self.aligned(place.saturating_sub(BLOCK_BYTES).max(self.start));
        // A little more on both sides, to see where characters begin.
        let from = nearest.saturating_sub(4).max(self.start);
        let bytes = self.bytes.read(from, place + 4)?;
        let found = break_before(&bytes, index(self.aligned(place) - from), self.encoding);
        let character = |at: usize| from + character_start(&bytes, at, self.encoding) as u64;
        if found.is_none() && from > self.start {
            let piece = nearest.max(place - place % PIECE_BYTES as u64);
            return Ok(Edge {
                at: character(index(piece - from)),
                starts_line: false,
            });
        }
        let line = found.unwrap_or_default();
        let pieces = (index(place - from) - line) / PIECE_BYTES;
        Ok(Edge {
            at: if pieces == 0 {
                from + line as u64
            } else {
                character(line + pieces * PIECE_BYTES)
            },
            starts_line: pieces == 0,
        })
    }

    /// The lines from `edge` on; none at the end of the file.
    pub fn block_after(&mut self, edge: Edge) -> Result<Option<Block>, Missing> {
        self.some_after(edge, BLOCK_LINES)
    }

    /// The same with at most so many lines.
    pub(crate) fn some_after(&mut self, edge: Edge, most: usize) -> Result<Option<Block>, Missing> {
        if edge.at >= self.end() {
            return Ok(None);
        }
        self.reach(edge.at + BLOCK_BYTES + 4)?;
        // A little more than a block, to see where its last character ends.
        let mut bytes = self.bytes.read(edge.at, edge.at + BLOCK_BYTES + 4)?;
        self.decide(&bytes);
        if bytes.len() as u64 > BLOCK_BYTES {
            bytes.truncate(character_start(&bytes, index(BLOCK_BYTES), self.encoding));
            // A line that goes on behind the block is cut there; its pieces go on in the next one.
            if let Some(last) = break_before(&bytes, bytes.len(), self.encoding) {
                bytes.truncate(last);
            }
        }
        let lines = lines_from(edge.at, &bytes, edge, self.encoding, most);
        Ok(self.block(lines, &bytes, edge.at))
    }

    /// The lines before the byte `to`, where a line or a piece begins; none at the beginning of the text.
    pub fn block_before(&mut self, to: u64) -> Result<Option<Block>, Missing> {
        self.some_before(to, BLOCK_LINES)
    }

    /// The same with at most so many lines.
    pub(crate) fn some_before(&mut self, to: u64, most: usize) -> Result<Option<Block>, Missing> {
        if to <= self.start {
            return Ok(None);
        }
        self.reach(to)?;
        let from = self.aligned(to.saturating_sub(BLOCK_BYTES).max(self.start));
        // A little more than a block, to see whether a line or a character begins there.
        let read_from = from.saturating_sub(4).max(self.start);
        let bytes = self.bytes.read(read_from, to)?;
        self.decide(&bytes);
        let before = index(from - read_from);
        let mut edge = (before, true);
        if before > 0 && break_before(&bytes, before, self.encoding) != Some(before) {
            let next = break_after(&bytes, before, self.encoding).filter(|at| *at < bytes.len());
            edge = match next {
                Some(next) => (next, true),
                None => (character_start(&bytes, before, self.encoding), false),
            };
        }
        let edge = Edge {
            at: read_from + edge.0 as u64,
            starts_line: edge.1,
        };
        let mut lines = lines_from(read_from, &bytes, edge, self.encoding, usize::MAX);
        lines.drain(..lines.len().saturating_sub(most));
        Ok(self.block(lines, &bytes, read_from))
    }

    fn block(&self, lines: Vec<Piece>, bytes: &[u8], from: u64) -> Option<Block> {
        let (first, last) = (lines.first()?.from, lines.last()?.to);
        let bytes = bytes.get(index(first - from)..index(last - from))?;
        let is_open = last >= self.end()
            && break_before(bytes, bytes.len(), self.encoding) != Some(bytes.len());
        Some(Block {
            from: first,
            to: last,
            is_open,
            bytes: bytes.to_vec(),
            lines,
        })
    }

    /// UTF-16 has its characters at even places.
    fn aligned(&self, at: u64) -> u64 {
        if self.encoding.is_utf16() {
            at - at % 2
        } else {
            at
        }
    }

    /// Learns the encoding from the first bytes that tell it.
    fn decide(&mut self, bytes: &[u8]) {
        if self.decoding == Decoding::Assumed
            && let Some(encoding) = TextEncoding::of_part(bytes)
        {
            self.encoding = encoding;
            self.decoding = Decoding::Told;
        }
    }
}
