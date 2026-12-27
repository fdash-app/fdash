//! How the bytes of a file are read as text, and where its characters begin, so that a file can be read from any place.
//! The rules are those of the web app's text viewer (`plugins/text-viewer/src/text-encoding.ts`).

use fdash_contracts::TextEncodingDto;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextEncoding {
    #[default]
    Utf8,
    Windows1252,
    Utf16Le,
    Utf16Be,
}

impl TextEncoding {
    /// What it is called in the header of the viewer.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Windows1252 => "Windows-1252",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
        }
    }

    pub const fn dto(self) -> TextEncodingDto {
        match self {
            Self::Utf8 => TextEncodingDto::Utf8,
            Self::Windows1252 => TextEncodingDto::Windows1252,
            Self::Utf16Le => TextEncodingDto::Utf16le,
            Self::Utf16Be => TextEncodingDto::Utf16be,
        }
    }

    pub const fn is_utf16(self) -> bool {
        matches!(self, Self::Utf16Le | Self::Utf16Be)
    }

    /// The encoding a byte order mark at the start of a file names, and how many bytes the mark has.
    pub fn of_mark(start: &[u8]) -> Option<(Self, usize)> {
        match start {
            [0xef, 0xbb, 0xbf, ..] => Some((Self::Utf8, 3)),
            [0xff, 0xfe, ..] => Some((Self::Utf16Le, 2)),
            [0xfe, 0xff, ..] => Some((Self::Utf16Be, 2)),
            _ => None,
        }
    }

    /// A file that is known whole: UTF-8 when all of it is, else Windows-1252, which reads any byte.
    pub fn of_whole(bytes: &[u8]) -> Self {
        if std::str::from_utf8(bytes).is_ok() {
            Self::Utf8
        } else {
            Self::Windows1252
        }
    }

    /// What a part of a file without a mark says by its bytes over 127: UTF-8 when it has more characters than broken
    /// bytes, nothing when it has neither. The part may begin and end inside of a character.
    pub fn of_part(bytes: &[u8]) -> Option<Self> {
        let begun = bytes
            .iter()
            .take(3)
            .take_while(|byte| is_continuation(**byte));
        let mut rest = bytes.get(begun.count()..).unwrap_or_default();
        let (mut characters, mut broken) = (0_usize, 0_usize);
        while let Some(step) = first_step(rest, Self::Utf8) {
            match step.character {
                Some(character) if character.is_ascii() => {}
                Some(_) => characters += 1,
                None if step.is_cut => break,
                None => broken += 1,
            }
            rest = rest.get(step.bytes..).unwrap_or_default();
        }
        match characters + broken {
            0 => None,
            _ if characters > broken => Some(Self::Utf8),
            _ => Some(Self::Windows1252),
        }
    }
}

/// Whether some of the bytes are shown as U+FFFD because they are no text.
pub(crate) fn has_broken(bytes: &[u8], encoding: TextEncoding) -> bool {
    match encoding {
        TextEncoding::Utf8 => std::str::from_utf8(bytes).is_err(),
        TextEncoding::Windows1252 => false,
        _ => steps(bytes, encoding).any(|(_, step)| step.character.is_none()),
    }
}

/// One character of a text, or the broken bytes that are shown as one U+FFFD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub bytes: usize,
    pub character: Option<char>,
    /// It may be a character, but the bytes end in it.
    pub is_cut: bool,
}

impl Step {
    const fn character(bytes: usize, character: char) -> Self {
        Self {
            bytes,
            character: Some(character),
            is_cut: false,
        }
    }

    const fn broken(bytes: usize, is_cut: bool) -> Self {
        Self {
            bytes,
            character: None,
            is_cut,
        }
    }
}

/// The first character of `bytes`; nothing at their end. Broken bytes are taken together as browsers do.
pub(crate) fn first_step(bytes: &[u8], encoding: TextEncoding) -> Option<Step> {
    let first = *bytes.first()?;
    Some(match encoding {
        TextEncoding::Windows1252 => Step::character(1, windows_1252(first)),
        TextEncoding::Utf8 if first < 0x80 => Step::character(1, char::from(first)),
        TextEncoding::Utf8 => {
            let some = bytes.get(..4).unwrap_or(bytes);
            let whole = match std::str::from_utf8(some) {
                Ok(text) => text,
                Err(error) => {
                    let whole = some.get(..error.valid_up_to()).unwrap_or_default();
                    if whole.is_empty() {
                        let broken = error.error_len();
                        return Some(Step::broken(broken.unwrap_or(some.len()), broken.is_none()));
                    }
                    std::str::from_utf8(whole).unwrap_or_default()
                }
            };
            let character = whole.chars().next()?;
            Step::character(character.len_utf8(), character)
        }
        TextEncoding::Utf16Le | TextEncoding::Utf16Be => {
            let unit = |at: usize| {
                let pair = [*bytes.get(at)?, *bytes.get(at + 1)?];
                Some(if encoding == TextEncoding::Utf16Le {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                })
            };
            let Some(high) = unit(0) else {
                return Some(Step::broken(1, true));
            };
            let units = [high, unit(2).unwrap_or_default()];
            match char::decode_utf16(units).next()? {
                Ok(character) => Step::character(character.len_utf16() * 2, character),
                Err(_) => Step::broken(2, bytes.len() < 4),
            }
        }
    })
}

/// The characters of `bytes` with the places where they begin.
pub fn steps(bytes: &[u8], encoding: TextEncoding) -> impl Iterator<Item = (usize, Step)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let step = first_step(bytes.get(at..)?, encoding)?;
        let begins = at;
        at += step.bytes;
        Some((begins, step))
    })
}

/// The place at or before `at` where a character begins. For UTF-16 `bytes` have to begin at an even byte of the file.
pub(crate) fn character_start(bytes: &[u8], at: usize, encoding: TextEncoding) -> usize {
    if encoding == TextEncoding::Windows1252 || at == 0 || at >= bytes.len() {
        return at.min(bytes.len());
    }
    if encoding == TextEncoding::Utf8 {
        let is_inside = |at: usize| bytes.get(at).is_some_and(|byte| is_continuation(*byte));
        let mut start = at;
        while start > 0 && at - start < 3 && is_inside(start) {
            start -= 1;
        }
        let step = bytes
            .get(start..)
            .and_then(|rest| first_step(rest, encoding));
        let holds = step.is_some_and(|step| step.character.is_some() && start + step.bytes > at);
        return if holds { start } else { at };
    }
    let even = at - at % 2;
    let Some(before) = even.checked_sub(2) else {
        return even;
    };
    let step = bytes
        .get(before..)
        .and_then(|rest| first_step(rest, encoding));
    if step.is_some_and(|step| step.bytes == 4) {
        before
    } else {
        even
    }
}

/// The bytes of a line feed.
pub(crate) const fn line_feed(encoding: TextEncoding) -> &'static [u8] {
    match encoding {
        TextEncoding::Utf16Le => &[0x0a, 0x00],
        TextEncoding::Utf16Be => &[0x00, 0x0a],
        TextEncoding::Utf8 | TextEncoding::Windows1252 => &[0x0a],
    }
}

const fn is_continuation(byte: u8) -> bool {
    byte & 0xc0 == 0x80
}

/// The bytes from 0x80 to 0x9f as browsers read them; the others are those of Unicode.
const HIGH: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

fn windows_1252(byte: u8) -> char {
    let high = byte
        .checked_sub(0x80)
        .and_then(|at| HIGH.get(usize::from(at)));
    high.copied().unwrap_or(char::from(byte))
}
