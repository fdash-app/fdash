//! The encodings a text file is read in.

use encoding_rs::Encoding;

/// How the bytes of a text file are read. A line ends with a line feed in each of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextEncoding {
    Utf8,
    Windows1250,
    Iso88592,
    Windows1252,
    Utf16Le,
    Utf16Be,
}

/// The byte from which on the encodings of one byte differ; those before it are ASCII in all of them.
const UPPER: u8 = 0x80;

impl TextEncoding {
    pub const ALL: [Self; 6] = [
        Self::Utf8,
        Self::Windows1250,
        Self::Iso88592,
        Self::Windows1252,
        Self::Utf16Le,
        Self::Utf16Be,
    ];

    pub(crate) fn library(self) -> &'static Encoding {
        match self {
            Self::Utf8 => encoding_rs::UTF_8,
            Self::Windows1250 => encoding_rs::WINDOWS_1250,
            Self::Iso88592 => encoding_rs::ISO_8859_2,
            Self::Windows1252 => encoding_rs::WINDOWS_1252,
            Self::Utf16Le => encoding_rs::UTF_16LE,
            Self::Utf16Be => encoding_rs::UTF_16BE,
        }
    }

    /// The characters of the bytes from 0x80 on, 128 of them, when every character has one byte. Bytes without a letter are
    /// control characters, as browsers read them.
    pub fn upper(self) -> Option<Vec<char>> {
        if !self.library().is_single_byte() {
            return None;
        }
        let bytes: Vec<_> = (UPPER..=u8::MAX).collect();
        let (text, _) = self.library().decode_without_bom_handling(&bytes);
        Some(text.chars().collect())
    }

    /// The encoding a byte order mark at the start of a file names, and how many bytes the mark has.
    pub(crate) fn of_mark(start: &[u8]) -> Option<(Self, usize)> {
        match start {
            [0xef, 0xbb, 0xbf, ..] => Some((Self::Utf8, 3)),
            [0xff, 0xfe, ..] => Some((Self::Utf16Le, 2)),
            [0xfe, 0xff, ..] => Some((Self::Utf16Be, 2)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TextEncoding;

    #[test]
    fn an_encoding_of_one_byte_has_a_character_for_every_byte() {
        for encoding in TextEncoding::ALL {
            let Some(upper) = encoding.upper() else {
                assert!(matches!(
                    encoding,
                    TextEncoding::Utf8 | TextEncoding::Utf16Le | TextEncoding::Utf16Be
                ));
                continue;
            };
            assert_eq!(upper.len(), 128, "{encoding:?}");
            assert!(
                !upper.contains(&char::REPLACEMENT_CHARACTER),
                "{encoding:?}"
            );
        }
        let letter =
            |encoding: TextEncoding, byte: u8| encoding.upper().unwrap()[usize::from(byte - 0x80)];
        assert_eq!(letter(TextEncoding::Windows1250, 0x9a), 'š');
        assert_eq!(letter(TextEncoding::Iso88592, 0xb9), 'š');
        assert_eq!(letter(TextEncoding::Windows1252, 0x80), '€');
        assert_eq!(letter(TextEncoding::Windows1252, 0x81), '\u{81}');
    }
}
