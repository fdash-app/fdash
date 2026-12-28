//! The text of a file from any place on: which bytes are read for it, how they are decoded and where its lines begin.

use std::mem::replace;
use std::num::NonZeroUsize;

use super::block::Block;
use super::bytes::{FileBytes, PART_BYTES, index};
use super::charset::{Charset, TextEncoding, character_start, is_part_utf8, mark_of};
use super::letters::{EncodingAsk, Letters};
use super::lines::{
    Edge, Piece, break_after, break_before, count_breaks, lines_from, looks_binary,
};
use super::piece_length::{BLOCK_BYTES, PieceLength};
use super::ranges::{Missing, News, RangeAnswer};

/// The most lines of a block.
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
    pub charset: Charset,
    letters: Letters,
    /// The encoding the user or a plugin chose, whatever the bytes tell.
    chosen: Option<TextEncoding>,
    decoding: Decoding,
    pub is_binary: bool,
    is_small: bool,
    /// It is no file but a text from memory, which is text whatever characters it has.
    is_own: bool,
    /// Behind the byte order mark.
    pub start: u64,
    /// The most of a line shown as one.
    piece: PieceLength,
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

    /// Reads it in this encoding, or in the one its bytes tell. `false` when it is read so already; else it has to be
    /// opened again. A text from memory has no encoding to choose.
    pub fn read_as(&mut self, chosen: Option<TextEncoding>) -> bool {
        let is_new = !self.is_own && self.chosen != chosen;
        if is_new {
            self.chosen = chosen;
            self.decoding = Decoding::Unknown;
        }
        is_new
    }

    /// The encoding that was chosen.
    pub fn chosen(&self) -> Option<TextEncoding> {
        self.chosen
    }

    /// What the core has to be asked to read it.
    pub fn asks_encoding(&mut self) -> Option<EncodingAsk> {
        self.letters.ask()
    }

    /// Takes the answer to that, or that there is none; `false` when nobody waits for it.
    pub fn told_encoding(&mut self, id: u64, charset: Option<Charset>) -> bool {
        self.letters.take(id, charset)
    }

    pub fn end(&self) -> u64 {
        self.bytes.size()
    }

    /// Cuts lines from now on only when they have more bytes than this, or than usual; `false` when it was so already.
    pub(crate) fn cut_lines_after(&mut self, bytes: Option<NonZeroUsize>) -> bool {
        let was = replace(&mut self.piece, PieceLength::of(bytes));
        self.piece != was
    }

    /// Whether it is small enough to be laid out whole; one that grows ends to be.
    pub fn is_small(&self) -> bool {
        self.is_small && self.end() <= SMALL_BYTES
    }

    /// Whether it is known how what is not read yet is decoded; the rest of a small file may still tell another encoding
    /// than its first part.
    pub(crate) fn is_told(&self) -> bool {
        !matches!(self.decoding, Decoding::Unknown | Decoding::Begun)
    }

    /// Takes the answer to a question.
    pub fn take(&mut self, id: u64, answer: RangeAnswer) -> News {
        let news = self.bytes.take(id, answer);
        if news == News::Replaced {
            self.letters.forget();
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
        // The mark of another encoding than the chosen one is read as text, as the core does.
        let mark = mark_of(&start);
        let mark = mark.filter(|(named, _)| self.chosen.is_none_or(|chosen| chosen == *named));
        let named = self.chosen.or(mark.map(|(named, _)| named));
        let is_utf16 = named.and_then(Charset::of).is_some_and(|it| it.is_utf16());
        let whole = self.whole();
        let begins =
            whole.is_err() && mark.is_none() && !is_utf16 && near + 2 * BLOCK_BYTES <= PART_BYTES;
        if !(begins && self.begin()?) {
            self.learn(named, whole?, &[(near, &around), (0, &start)])?;
        }
        self.is_binary = !self.is_own && !is_utf16 && looks_binary(&start);
        self.start = mark.map_or(0, |(_, bytes)| bytes as u64);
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
            (self.charset, self.decoding) = (Charset::Utf8, Decoding::Begun);
            // As if the rest had as many lines; seldom the whole file corrects it.
            let lines = count_breaks(&first, &Charset::Utf8) as u64 * self.end() / PART_BYTES;
            self.is_small = lines <= SMALL_LINES as u64;
        }
        Ok(begins)
    }

    /// Takes the encoding that was chosen or that a mark names, else what all of a small file or `parts` of a large one
    /// tell.
    fn learn(
        &mut self,
        named: Option<TextEncoding>,
        whole: Option<Vec<u8>>,
        parts: &[(u64, &[u8])],
    ) -> Result<(), Missing> {
        // Its bytes tell the encoding of a binary file too: text with many controls keeps its accents.
        let told = match (named, &whole) {
            (Some(named), _) => Some(self.letters.of(named)?),
            (None, Some(whole)) if std::str::from_utf8(whole).is_ok() => Some(Charset::Utf8),
            (None, Some(_)) => Some(self.letters.found(0)?),
            (None, None) => {
                let mut told = None;
                for (from, bytes) in parts {
                    if told.is_none() {
                        told = self.told_by(*from, bytes)?;
                    }
                }
                told
            }
        };
        self.decoding = match told {
            Some(_) => Decoding::Told,
            None => Decoding::Assumed,
        };
        self.charset = told.unwrap_or_default();
        let lines = whole.map(|whole| count_breaks(&whole, &self.charset));
        self.is_small = lines.is_some_and(|lines| lines <= SMALL_LINES);
        Ok(())
    }

    /// What a part of a large file tells of its encoding.
    fn told_by(&mut self, from: u64, bytes: &[u8]) -> Result<Option<Charset>, Missing> {
        Ok(match is_part_utf8(bytes) {
            None => None,
            Some(true) => Some(Charset::Utf8),
            // The byte itself, so that the core looks at a part of the file that has it.
            Some(false) => {
                let first = bytes.iter().position(|byte| !byte.is_ascii());
                Some(
                    self.letters
                        .found(from + first.unwrap_or_default() as u64)?,
                )
            }
        })
    }

    /// Learns from the whole of a small file that was begun, once it is here.
    pub(crate) fn finish(&mut self) -> Result<(), Missing> {
        if self.decoding == Decoding::Begun {
            let whole = self.whole()?;
            self.learn(self.chosen, whole, &[])?;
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
        let nearest = self.aligned(
            place
                .saturating_sub(self.piece.block_bytes())
                .max(self.start),
        );
        let piece_bytes = self.piece.bytes();
        // A little more on both sides, to see where characters begin.
        let from = nearest.saturating_sub(4).max(self.start);
        let bytes = self.bytes.read(from, place + 4)?;
        let found = break_before(&bytes, index(self.aligned(place) - from), &self.charset);
        let character = |at: usize| from + character_start(&bytes, at, &self.charset) as u64;
        if found.is_none() && from > self.start {
            let piece = nearest.max(place - place % piece_bytes as u64);
            return Ok(Edge {
                at: character(index(piece - from)),
                starts_line: false,
            });
        }
        let line = found.unwrap_or_default();
        let pieces = (index(place - from) - line) / piece_bytes;
        Ok(Edge {
            at: if pieces == 0 {
                from + line as u64
            } else {
                character(line + pieces * piece_bytes)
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
        let most_bytes = self.piece.block_bytes();
        self.reach(edge.at + most_bytes + 4)?;
        // A little more than a block, to see where its last character ends.
        let mut bytes = self.bytes.read(edge.at, edge.at + most_bytes + 4)?;
        self.decide(edge.at, &bytes)?;
        if bytes.len() as u64 > most_bytes {
            bytes.truncate(character_start(&bytes, index(most_bytes), &self.charset));
            // A line that goes on behind the block is cut there; its pieces go on in the next one.
            if let Some(last) = break_before(&bytes, bytes.len(), &self.charset) {
                bytes.truncate(last);
            }
        }
        let lines = lines_from(edge.at, &bytes, edge, &self.charset, most, self.piece);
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
        let from = self.aligned(to.saturating_sub(self.piece.block_bytes()).max(self.start));
        // A little more than a block, to see whether a line or a character begins there.
        let read_from = from.saturating_sub(4).max(self.start);
        let bytes = self.bytes.read(read_from, to)?;
        self.decide(read_from, &bytes)?;
        let before = index(from - read_from);
        let mut edge = (before, true);
        if before > 0 && break_before(&bytes, before, &self.charset) != Some(before) {
            let next = break_after(&bytes, before, &self.charset).filter(|at| *at < bytes.len());
            edge = match next {
                Some(next) => (next, true),
                None => (character_start(&bytes, before, &self.charset), false),
            };
        }
        let edge = Edge {
            at: read_from + edge.0 as u64,
            starts_line: edge.1,
        };
        let mut lines = lines_from(
            read_from,
            &bytes,
            edge,
            &self.charset,
            usize::MAX,
            self.piece,
        );
        lines.drain(..lines.len().saturating_sub(most));
        Ok(self.block(lines, &bytes, read_from))
    }

    fn block(&self, lines: Vec<Piece>, bytes: &[u8], from: u64) -> Option<Block> {
        let (first, last) = (lines.first()?.from, lines.last()?.to);
        let bytes = bytes.get(index(first - from)..index(last - from))?;
        let is_open = last >= self.end()
            && break_before(bytes, bytes.len(), &self.charset) != Some(bytes.len());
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
        if self.charset.is_utf16() {
            at - at % 2
        } else {
            at
        }
    }

    /// Learns the encoding from the first bytes that tell it.
    fn decide(&mut self, from: u64, bytes: &[u8]) -> Result<(), Missing> {
        if self.decoding == Decoding::Assumed
            && let Some(charset) = self.told_by(from, bytes)?
        {
            self.charset = charset;
            self.decoding = Decoding::Told;
        }
        Ok(())
    }
}
