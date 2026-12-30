//! What came with an input, written so that the bytes read as it was typed.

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
        let is = |unit: Option<usize>, end: LineEnd| {
            let bytes = unit.and_then(|unit| self.bytes_at(unit));
            bytes.is_some_and(|bytes| LineEnd::of(bytes, charset) == Some(end))
        };
        loop {
            let came = after.get(found.came.clone()).unwrap_or_default();
            let (letters, bytes) = encode_all(came, charset, line_end);
            let left = self.letters().before(found.went.start);
            let right = self.letters().from(found.went.end);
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
                let is_after_half = left
                    .and_then(|left| self.bytes_at(left))
                    .is_some_and(is_half);
                (
                    (returns_left && begins_with_feed) || is_after_half,
                    ends_with_return && feeds_right,
                )
            };
            match (left, right) {
                (Some(left), _) if to_left => {
                    found.went.start = left;
                    found.came.start = left;
                }
                (_, Some(right)) if to_right => {
                    found.came.end += right + 1 - found.went.end;
                    found.went.end = right + 1;
                }
                _ => return (found, letters, bytes),
            }
        }
    }

    /// The bytes of the letter that begins at `unit`.
    fn bytes_at(&self, unit: usize) -> Option<&[u8]> {
        let from = self.mark() + self.letters().bytes_in(0..unit);
        self.bytes()
            .get(from..from + self.letters().bytes_in(unit..unit + 1))
    }
}
