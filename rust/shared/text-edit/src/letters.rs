//! The letters of a text, as a text area has them, and how many bytes of the file each one is.

use std::ops::Range;

use fdash_text_model::{Charset, mark_of, steps};

/// The second unit of a letter that has two; its bytes are counted with the first.
const SECOND: u8 = 0;
/// The encoding of the file has no such letter, so it has no bytes.
const LACKING: u8 = u8::MAX;

pub(crate) const LINE_FEED: u16 = 0x0a;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Letters {
    units: Vec<u16>,
    /// For each unit its number of bytes, or one of the two above. A letter has four at most, as has a line end.
    lengths: Vec<u8>,
    lacking: usize,
}

/// How many bytes the byte order mark takes that names the encoding the file is read in.
pub(crate) fn mark_length(bytes: &[u8], charset: &Charset) -> usize {
    let mark = mark_of(bytes).filter(|(encoding, _)| *encoding == charset.encoding());
    mark.map_or(0, |(_, length)| length)
}

impl Letters {
    /// The letters of a whole file, without its mark. Bytes that are no text are U+FFFD.
    pub(crate) fn read(file: &[u8], charset: &Charset) -> Self {
        let bytes = file.get(mark_length(file, charset)..).unwrap_or_default();
        let mut letters = Self::default();
        let mut return_before = false;
        for (_, step) in steps(bytes, charset) {
            let length = u8::try_from(step.bytes).unwrap_or(LACKING - 1);
            let character = step.character.unwrap_or(char::REPLACEMENT_CHARACTER);
            if character == '\n' && return_before {
                // Both are one line end.
                if let Some(last) = letters.lengths.last_mut() {
                    *last += length;
                }
            } else {
                let character = if character == '\r' { '\n' } else { character };
                letters.push(character, length);
            }
            return_before = character == '\r';
        }
        letters
    }

    pub(crate) fn push(&mut self, character: char, bytes: u8) {
        let mut units = [0; 2];
        for (at, unit) in character.encode_utf16(&mut units).iter().enumerate() {
            self.units.push(*unit);
            self.lengths.push(if at == 0 { bytes } else { SECOND });
        }
    }

    pub(crate) fn push_lacking(&mut self, unit: u16) {
        self.units.push(unit);
        self.lengths.push(LACKING);
        self.lacking += 1;
    }

    pub(crate) fn units(&self) -> &[u16] {
        &self.units
    }

    /// The units of each letter with the place where it begins; the place in bytes is counted from the first one.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        let mut byte = 0;
        let lengths = self.lengths.iter().enumerate();
        lengths.filter_map(move |(unit, length)| {
            let bytes = bytes_of(*length);
            byte += bytes;
            (*length != SECOND).then_some((unit, byte - bytes, bytes))
        })
    }

    /// How many bytes the letters in these units have.
    pub(crate) fn bytes_in(&self, units: Range<usize>) -> usize {
        let lengths = self.lengths.get(units).unwrap_or_default();
        lengths.iter().map(|length| bytes_of(*length)).sum()
    }

    /// The last letter before `unit` that has bytes.
    pub(crate) fn before(&self, unit: usize) -> Option<usize> {
        let lengths = self.lengths.get(..unit)?;
        lengths.iter().rposition(|length| bytes_of(*length) > 0)
    }

    /// The first letter from `unit` on that has bytes.
    pub(crate) fn from(&self, unit: usize) -> Option<usize> {
        let lengths = self.lengths.get(unit..)?;
        let found = lengths.iter().position(|length| bytes_of(*length) > 0)?;
        Some(unit + found)
    }

    /// Where the letter with the byte `byte` begins, counted without the mark; the end of the text for a later one.
    pub(crate) fn unit_at(&self, byte: usize) -> usize {
        let mut letters = self.iter();
        let holds = |(_, begins, bytes): &(usize, usize, usize)| begins + bytes > byte;
        letters
            .find(holds)
            .map_or(self.units.len(), |(unit, ..)| unit)
    }

    /// Takes over the letters of `from` in these units.
    #[expect(
        clippy::naive_bytecount,
        reason = "only where letters are lacking; a crate for it would go to every browser"
    )]
    pub(crate) fn extend(&mut self, from: &Self, units: Range<usize>) {
        let lengths = from.lengths.get(units.clone()).unwrap_or_default();
        if from.has_lacking() {
            self.lacking += lengths.iter().filter(|length| **length == LACKING).count();
        }
        self.lengths.extend_from_slice(lengths);
        self.units
            .extend_from_slice(from.units.get(units).unwrap_or_default());
    }

    pub(crate) fn append(&mut self, more: &Self) {
        let end = self.units.len();
        self.splice(end..end, more);
    }

    #[expect(
        clippy::naive_bytecount,
        reason = "only what one input took away; a crate for it would go to every browser"
    )]
    pub(crate) fn splice(&mut self, units: Range<usize>, came: &Self) {
        if units.start > units.end || units.end > self.units.len() {
            return;
        }
        let went = self.lengths.get(units.clone()).unwrap_or_default();
        let went = went.iter().filter(|length| **length == LACKING).count();
        self.lacking = self.lacking + came.lacking - went;
        self.units.splice(units.clone(), came.units.iter().copied());
        self.lengths.splice(units, came.lengths.iter().copied());
    }

    pub(crate) const fn has_lacking(&self) -> bool {
        self.lacking > 0
    }

    /// The units that have no bytes as the encoding lacks their letters.
    pub(crate) fn lacking(&self) -> impl Iterator<Item = u16> + '_ {
        let units = self.units.iter().zip(&self.lengths);
        // Nothing is looked through while there are none.
        let units = units.take(if self.has_lacking() { usize::MAX } else { 0 });
        units.filter_map(|(unit, length)| (*length == LACKING).then_some(*unit))
    }

    pub(crate) fn without_lacking(&self) -> Self {
        let kept = self.units.iter().zip(&self.lengths);
        let kept = kept.filter(|(_, length)| **length != LACKING);
        let (units, lengths) = kept.map(|(unit, length)| (*unit, *length)).unzip();
        Self {
            units,
            lengths,
            lacking: 0,
        }
    }
}

const fn bytes_of(length: u8) -> usize {
    if length == LACKING {
        0
    } else {
        length as usize
    }
}
