//! What came with an input, written so that the bytes read as it was typed.

use std::ops::Range;

use crate::difference::Difference;
use crate::edited_text::EditedText;
use crate::encode::encode_all;
use crate::letters::{LINE_FEED, Letters};
use crate::line_ends::LineEnd;

impl EditedText {
    /// The letters that came, written so that the text reads as it was typed. More of it may have to be written for that: a lone
    /// return before a lone line feed would be read as one line end.
    pub(crate) fn written(
        &self,
        mut found: Difference,
        after: &[u16],
    ) -> (Difference, Letters, Vec<u8>) {
        let (line_end, charset) = (self.line_end(), self.charset());
        loop {
            let came = after.get(found.came.clone()).unwrap_or_default();
            let (letters, bytes) = encode_all(came, charset, line_end);
            let at = self.mark() + self.letters().bytes_in(0..found.went.start);
            match self.joined(found.went.clone(), at, &letters, &bytes) {
                (Some(left), _) => {
                    found.went.start = left;
                    found.came.start = left;
                }
                (_, Some(right)) => {
                    found.came.end += right + 1 - found.went.end;
                    found.went.end = right + 1;
                }
                _ => return (found, letters, bytes),
            }
        }
    }

    /// The byte of the file at which the letter at `unit` begins, when that at `from` begins at `at`. Takes as long as they are apart.
    pub(crate) fn byte_from(&self, (from, at): (usize, usize), unit: usize) -> usize {
        if unit < from {
            at - self.letters().bytes_in(unit..from)
        } else {
            at + self.letters().bytes_in(from..unit)
        }
    }

    /// The letter before and the one after the units `went` that have to be written anew with what comes there: else the two, or one of
    /// them and what comes, would be read otherwise. `letters` and `bytes` are what comes.
    pub(crate) fn joined(
        &self,
        went: Range<usize>,
        at: usize,
        letters: &Letters,
        bytes: &[u8],
    ) -> (Option<usize>, Option<usize>) {
        let (line_end, charset) = (self.line_end(), self.charset());
        let bytes_at = |unit: usize| {
            let from = self.byte_from((went.start, at), unit);
            self.bytes()
                .get(from..from + self.letters().bytes_in(unit..unit + 1))
        };
        // Every line end is a line feed among the letters.
        let is = |unit: Option<usize>, end: LineEnd| {
            let unit = unit.filter(|unit| self.units().get(*unit) == Some(&LINE_FEED));
            let bytes = unit.and_then(bytes_at);
            bytes.is_some_and(|bytes| LineEnd::of(bytes, charset) == Some(end))
        };
        let left = self.letters().before(went.start);
        let right = self.letters().from(went.end);
        let of_bytes = |unit: Option<usize>| {
            let unit = unit.and_then(|unit| letters.units().get(unit));
            unit == Some(&LINE_FEED)
        };
        let (first, last) = (letters.from(0), letters.before(letters.units().len()));
        let returns_left = is(left, LineEnd::Return);
        let feeds_right = is(right, LineEnd::LineFeed);
        let (to_left, to_right) = if bytes.is_empty() {
            let meets = returns_left && feeds_right;
            (
                meets && line_end != LineEnd::Return,
                meets && line_end == LineEnd::Return,
            )
        } else {
            let begins_with_feed = line_end == LineEnd::LineFeed && of_bytes(first);
            let ends_with_return = line_end == LineEnd::Return && of_bytes(last);
            // The last byte of a file in UTF-16 may be half a letter, which would take a byte of the next one.
            let is_half = |bytes: &[u8]| charset.is_utf16() && bytes.len() % 2 == 1;
            let is_after_half = left.and_then(bytes_at).is_some_and(is_half);
            (
                (returns_left && begins_with_feed) || is_after_half,
                ends_with_return && feeds_right,
            )
        };
        (left.filter(|_| to_left), right.filter(|_| to_right))
    }
}
