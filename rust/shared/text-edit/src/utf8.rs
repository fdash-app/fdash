//! A whole text in UTF-8, which has every letter.

use fdash_text_model::Charset;

use crate::encode::encode_all;
use crate::letters::{LINE_FEED, Letters};
use crate::line_ends::LineEnd;

/// The letters and the bytes of them. `text` are those they have in `charset`, without a mark. Every line end stays what it is.
pub(crate) fn in_utf8(letters: &Letters, text: &[u8], charset: &Charset) -> (Letters, Vec<u8>) {
    let units = letters.units();
    let (mut written, mut bytes) = (Letters::default(), Vec::new());
    let mut write = |units: Option<&[u16]>, line_end: LineEnd| {
        let (line, own) = encode_all(units.unwrap_or_default(), &Charset::Utf8, line_end);
        written.append(&line);
        bytes.extend(own);
    };
    let mut from = 0;
    for (unit, byte, length) in letters.iter() {
        if units.get(unit) != Some(&LINE_FEED) {
            continue;
        }
        let own = text.get(byte..byte + length).unwrap_or_default();
        let line_end = LineEnd::of(own, charset).unwrap_or_default();
        write(units.get(from..=unit), line_end);
        from = unit + 1;
    }
    write(units.get(from..), LineEnd::default());
    (written, bytes)
}
