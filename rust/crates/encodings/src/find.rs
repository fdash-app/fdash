//! Finds out the encoding of a text without a byte order mark by its bytes.

use std::ops::Range;

use crate::TextEncoding;
use crate::evidence::of_one_byte;

/// A file of at most this size is looked at whole before anything of it is decoded.
pub(crate) const WHOLE_BYTES: usize = 2 << 20;
/// What is looked at together of a larger one.
pub(crate) const PART_BYTES: usize = 64 << 10;

/// The bytes of a file that tell its encoding to [`encoding_of`]: all of a small one, of a larger one the part with `byte`.
pub const fn telling_part(size: u64, byte: u64) -> Range<u64> {
    if size <= WHOLE_BYTES as u64 {
        return 0..size;
    }
    let from = byte - byte % PART_BYTES as u64;
    let end = from.saturating_add(PART_BYTES as u64);
    from..if end < size { end } else { size }
}

/// The encoding of a file of `size` bytes, by those of [`telling_part`]; UTF-8 when they are all ASCII.
pub fn encoding_of(bytes: &[u8], size: u64) -> TextEncoding {
    if let Some((named, _)) = TextEncoding::of_mark(bytes).filter(|_| size <= WHOLE_BYTES as u64) {
        return named;
    }
    if size <= WHOLE_BYTES as u64 {
        return of_whole(bytes);
    }
    // The part may begin inside of a character, which is not a broken one.
    let is_inside = |byte: &&u8| **byte & 0xc0 == 0x80;
    let inside = bytes.iter().take(3).take_while(is_inside).count();
    let begun = bytes.get(inside..).unwrap_or_default();
    of_part(begun).unwrap_or(TextEncoding::Utf8)
}

/// The encoding of a file that is known whole: UTF-8 when all of it is.
pub(crate) fn of_whole(bytes: &[u8]) -> TextEncoding {
    if std::str::from_utf8(bytes).is_ok() {
        TextEncoding::Utf8
    } else {
        of_one_byte(bytes)
    }
}

/// What a part of a file says by its bytes over 127: UTF-8 when it has more characters than broken bytes, nothing when it
/// has neither. It begins with a character and may end inside of one, which says nothing.
pub(crate) fn of_part(bytes: &[u8]) -> Option<TextEncoding> {
    let (mut characters, mut broken, mut is_cut) = (0_usize, 0_usize, false);
    for chunk in bytes.utf8_chunks() {
        characters += chunk.valid().chars().filter(|it| !it.is_ascii()).count();
        broken += usize::from(!chunk.invalid().is_empty());
        let rest = std::str::from_utf8(chunk.invalid()).err();
        is_cut = rest.is_some_and(|rest| rest.error_len().is_none());
    }
    broken -= usize::from(is_cut);
    match characters + broken {
        0 => None,
        _ if characters > broken => Some(TextEncoding::Utf8),
        _ => Some(of_one_byte(bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::{PART_BYTES, encoding_of, telling_part};
    use crate::TextEncoding;

    const CZECH: &str = "Příliš žluťoučký kůň úpěl ďábelské ódy. Ještě že máme češtinu.\n";

    fn encoded(text: &str, encoding: TextEncoding) -> Vec<u8> {
        encoding.library().encode(text).0.into_owned()
    }

    #[test]
    fn czech_text_is_told_from_western_text() {
        for encoding in [TextEncoding::Windows1250, TextEncoding::Iso88592] {
            let bytes = encoded(&CZECH.repeat(20), encoding);
            assert_eq!(encoding_of(&bytes, bytes.len() as u64), encoding);
        }
        let french = encoded(
            "Où est passée la fenêtre du garçon ? Déjà là.\n",
            TextEncoding::Windows1252,
        );
        assert_eq!(
            encoding_of(&french, french.len() as u64),
            TextEncoding::Windows1252
        );
    }

    #[test]
    fn a_short_czech_note_with_few_accents_is_told() {
        let bytes = encoded(
            "Porada je ve středu v 9:00, přijď prosím včas.\n",
            TextEncoding::Windows1250,
        );
        assert_eq!(
            encoding_of(&bytes, bytes.len() as u64),
            TextEncoding::Windows1250
        );
    }

    #[test]
    fn a_large_file_is_told_by_the_part_with_a_byte() {
        let size = 5_000_000;
        let part = PART_BYTES as u64;
        assert_eq!(telling_part(1000, 900), 0..1000);
        assert_eq!(telling_part(size, 3 * part + 5), 3 * part..4 * part);
        assert_eq!(telling_part(size, size - 1).end, size);
        let bytes = encoded(CZECH, TextEncoding::Windows1250);
        assert_eq!(encoding_of(&bytes, size), TextEncoding::Windows1250);
        assert_eq!(
            encoding_of(&"日本".as_bytes()[1..], size),
            TextEncoding::Utf8
        );
        assert_eq!(encoding_of(b"only ASCII", size), TextEncoding::Utf8);
    }

    #[test]
    fn a_mark_decides() {
        assert_eq!(encoding_of(b"\xff\xfea\0", 4), TextEncoding::Utf16Le);
    }
}
