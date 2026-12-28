//! How the bytes of a file are read as text, and where its characters begin, so that a file can be read from any
//! place. UTF-8 and UTF-16 are known here; the letters of an encoding of one byte come from the core, which has the
//! tables of all of them (ADR-0060).

use std::sync::Arc;

pub use fdash_contracts::TextEncodingDto as TextEncoding;

/// How many bytes with their highest bit set there are.
const UPPER: usize = 128;

/// What reads the bytes of a file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Charset {
    #[default]
    Utf8,
    Utf16Le,
    Utf16Be,
    /// Each byte is a character: ASCII, and these from 0x80 on.
    OneByte(TextEncoding, Arc<[char; UPPER]>),
}

impl Charset {
    /// One that is known here; nothing for one whose letters the core has.
    pub const fn of(encoding: TextEncoding) -> Option<Self> {
        match encoding {
            TextEncoding::Utf8 => Some(Self::Utf8),
            TextEncoding::Utf16le => Some(Self::Utf16Le),
            TextEncoding::Utf16be => Some(Self::Utf16Be),
            _ => None,
        }
    }

    /// One of one byte with its characters from 0x80 on; nothing when there are not as many as there have to be.
    pub fn one_byte(encoding: TextEncoding, upper: &str) -> Option<Self> {
        let letters: Vec<char> = upper.chars().collect();
        let letters = <[char; UPPER]>::try_from(letters).ok()?;
        Some(Self::OneByte(encoding, Arc::new(letters)))
    }

    pub const fn encoding(&self) -> TextEncoding {
        match self {
            Self::Utf8 => TextEncoding::Utf8,
            Self::Utf16Le => TextEncoding::Utf16le,
            Self::Utf16Be => TextEncoding::Utf16be,
            Self::OneByte(encoding, _) => *encoding,
        }
    }

    pub const fn is_utf16(&self) -> bool {
        matches!(self, Self::Utf16Le | Self::Utf16Be)
    }
}

/// The encoding a byte order mark at the start of a file names, and how many bytes the mark has.
pub fn mark_of(start: &[u8]) -> Option<(TextEncoding, usize)> {
    match start {
        [0xef, 0xbb, 0xbf, ..] => Some((TextEncoding::Utf8, 3)),
        [0xff, 0xfe, ..] => Some((TextEncoding::Utf16le, 2)),
        [0xfe, 0xff, ..] => Some((TextEncoding::Utf16be, 2)),
        _ => None,
    }
}

/// What a part of a file without a mark says by its bytes over 127: it is UTF-8 when it has more characters than broken
/// bytes, and nothing is said when it has neither. The part may begin and end inside of a character.
pub fn is_part_utf8(bytes: &[u8]) -> Option<bool> {
    let begun = bytes
        .iter()
        .take(3)
        .take_while(|byte| is_continuation(**byte));
    let mut rest = bytes.get(begun.count()..).unwrap_or_default();
    let (mut characters, mut broken) = (0_usize, 0_usize);
    while let Some(step) = first_step(rest, &Charset::Utf8) {
        match step.character {
            Some(character) if character.is_ascii() => {}
            Some(_) => characters += 1,
            None if step.is_cut => break,
            None => broken += 1,
        }
        rest = rest.get(step.bytes..).unwrap_or_default();
    }
    (characters + broken > 0).then_some(characters > broken)
}

/// Whether some of the bytes are shown as U+FFFD because they are no text.
pub(crate) fn has_broken(bytes: &[u8], charset: &Charset) -> bool {
    match charset {
        Charset::Utf8 => std::str::from_utf8(bytes).is_err(),
        Charset::OneByte(..) => false,
        _ => steps(bytes, charset).any(|(_, step)| step.character.is_none()),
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
pub(crate) fn first_step(bytes: &[u8], charset: &Charset) -> Option<Step> {
    let first = *bytes.first()?;
    Some(match charset {
        Charset::OneByte(_, upper) => {
            let letter = usize::from(first).checked_sub(UPPER);
            let letter = letter.and_then(|at| upper.get(at).copied());
            Step::character(1, letter.unwrap_or(char::from(first)))
        }
        Charset::Utf8 if first < 0x80 => Step::character(1, char::from(first)),
        Charset::Utf8 => {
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
        Charset::Utf16Le | Charset::Utf16Be => {
            let unit = |at: usize| {
                let pair = [*bytes.get(at)?, *bytes.get(at + 1)?];
                Some(if matches!(charset, Charset::Utf16Le) {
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
                // A pair that the end of the file cuts is broken as a whole.
                Err(_) if bytes.len() == 3 && (0xd800..0xdc00).contains(&high) => {
                    Step::broken(3, true)
                }
                Err(_) => Step::broken(2, bytes.len() < 4),
            }
        }
    })
}

/// The characters of `bytes` with the places where they begin.
pub fn steps<'a>(
    bytes: &'a [u8],
    charset: &'a Charset,
) -> impl Iterator<Item = (usize, Step)> + 'a {
    let mut at = 0;
    std::iter::from_fn(move || {
        let step = first_step(bytes.get(at..)?, charset)?;
        let begins = at;
        at += step.bytes;
        Some((begins, step))
    })
}

/// The place at or before `at` where a character begins. For UTF-16 `bytes` have to begin at an even byte of the file.
pub(crate) fn character_start(bytes: &[u8], at: usize, charset: &Charset) -> usize {
    if matches!(charset, Charset::OneByte(..)) || at == 0 || at >= bytes.len() {
        return at.min(bytes.len());
    }
    if matches!(charset, Charset::Utf8) {
        let is_inside = |at: usize| bytes.get(at).is_some_and(|byte| is_continuation(*byte));
        let mut start = at;
        while start > 0 && at - start < 3 && is_inside(start) {
            start -= 1;
        }
        let step = bytes
            .get(start..)
            .and_then(|rest| first_step(rest, charset));
        let holds = step.is_some_and(|step| step.character.is_some() && start + step.bytes > at);
        return if holds { start } else { at };
    }
    let even = at - at % 2;
    let Some(before) = even.checked_sub(2) else {
        return even;
    };
    let step = bytes
        .get(before..)
        .and_then(|rest| first_step(rest, charset));
    if step.is_some_and(|step| step.bytes == 4) {
        before
    } else {
        even
    }
}

/// The bytes of a line feed.
pub(crate) const fn line_feed(charset: &Charset) -> &'static [u8] {
    match charset {
        Charset::Utf16Le => &[0x0a, 0x00],
        Charset::Utf16Be => &[0x00, 0x0a],
        Charset::Utf8 | Charset::OneByte(..) => &[0x0a],
    }
}

const fn is_continuation(byte: u8) -> bool {
    byte & 0xc0 == 0x80
}
