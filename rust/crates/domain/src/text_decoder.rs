//! Reads the bytes of a text file as characters: finds out their encoding, and says broken ones as U+FFFD.

/// How the bytes of a file are read as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEncoding {
    Utf8,
    /// Whatever is not one of the others; it reads any byte.
    Windows1252,
    Utf16le,
    Utf16be,
}

/// A file of at most this size is looked at whole before anything of it is decoded.
const WHOLE_BYTES: usize = 2 << 20;
/// What is looked at together of a larger one.
const BLOCK_BYTES: usize = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// Too little was seen.
    Open,
    /// All that was seen is ASCII, which UTF-8 and Windows-1252 read alike.
    Ascii,
    Made,
}

/// Decodes a file from its beginning, piece by piece. A byte order mark decides, and is no part of the text. Without one,
/// a file is UTF-8 when all of it is; of one over 2 MiB the first 64 KiB with a byte over 127 decide.
#[derive(Debug)]
pub struct TextDecoder {
    encoding: TextEncoding,
    decision: Decision,
    /// Bytes that are not decoded yet.
    held: Vec<u8>,
}

impl Default for TextDecoder {
    fn default() -> Self {
        Self {
            encoding: TextEncoding::Utf8,
            decision: Decision::Open,
            held: Vec::new(),
        }
    }
}

impl TextDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// `None` until enough was seen. It is UTF-8 while a large file has only ASCII, and may be another one later.
    pub fn encoding(&self) -> Option<TextEncoding> {
        (self.decision != Decision::Open).then_some(self.encoding)
    }

    /// Takes the next bytes and gives the text that is known with them.
    pub fn push(&mut self, bytes: &[u8]) -> String {
        self.held.extend_from_slice(bytes);
        self.decode(false)
    }

    /// The rest: the file has ended.
    pub fn finish(&mut self) -> String {
        self.decode(true)
    }

    fn decode(&mut self, is_end: bool) -> String {
        if self.decision == Decision::Open {
            self.look_at_start(is_end);
        }
        let mut text = String::new();
        while self.decision == Decision::Ascii && !self.held.is_empty() {
            let Some(block) = self
                .held
                .get(..BLOCK_BYTES)
                .or(is_end.then_some(self.held.as_slice()))
            else {
                break;
            };
            let ascii = block.iter().take_while(|byte| byte.is_ascii()).count();
            match of_block(block) {
                None if ascii > 0 => {
                    text.extend(self.held.drain(..ascii).map(char::from));
                }
                told => self.decide(told.unwrap_or(TextEncoding::Utf8)),
            }
        }
        if self.decision == Decision::Made {
            self.decode_held(is_end, &mut text);
        }
        text
    }

    fn look_at_start(&mut self, is_end: bool) {
        if self.held.len() < 3 && !is_end {
            return;
        }
        if let Some((encoding, mark)) = of_mark(&self.held) {
            self.held.drain(..mark);
            self.decide(encoding);
        } else if self.held.len() > WHOLE_BYTES {
            self.decision = Decision::Ascii;
        } else if is_end {
            let is_utf8 = std::str::from_utf8(&self.held).is_ok();
            self.decide(if is_utf8 {
                TextEncoding::Utf8
            } else {
                TextEncoding::Windows1252
            });
        }
    }

    fn decide(&mut self, encoding: TextEncoding) {
        self.encoding = encoding;
        self.decision = Decision::Made;
    }

    /// Decodes what is held, but a character at its end whose rest may still come.
    fn decode_held(&mut self, is_end: bool, text: &mut String) {
        let rest = match self.encoding {
            TextEncoding::Utf8 => decode_utf8(&self.held, is_end, text),
            TextEncoding::Windows1252 => {
                text.extend(self.held.iter().copied().map(windows_1252));
                0
            }
            TextEncoding::Utf16le => decode_utf16(&self.held, is_end, u16::from_le_bytes, text),
            TextEncoding::Utf16be => decode_utf16(&self.held, is_end, u16::from_be_bytes, text),
        };
        self.held.drain(..self.held.len() - rest);
    }
}

fn of_mark(start: &[u8]) -> Option<(TextEncoding, usize)> {
    match start {
        [0xef, 0xbb, 0xbf, ..] => Some((TextEncoding::Utf8, 3)),
        [0xff, 0xfe, ..] => Some((TextEncoding::Utf16le, 2)),
        [0xfe, 0xff, ..] => Some((TextEncoding::Utf16be, 2)),
        _ => None,
    }
}

/// UTF-8 when the block has more characters beyond ASCII than broken bytes, `None` when it has neither. It begins with a
/// character and may end inside of one.
fn of_block(block: &[u8]) -> Option<TextEncoding> {
    let (mut characters, mut broken) = (0_usize, 0_usize);
    for (valid, end) in utf8_parts(block) {
        characters += valid.chars().filter(|it| !it.is_ascii()).count();
        broken += usize::from(end == PartEnd::Broken);
    }
    match characters + broken {
        0 => None,
        _ if characters > broken => Some(TextEncoding::Utf8),
        _ => Some(TextEncoding::Windows1252),
    }
}

/// What follows a valid part of UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartEnd {
    Nothing,
    /// Bytes that are shown as one U+FFFD.
    Broken,
    /// This many bytes at the end that can be the beginning of a character.
    Cut(usize),
}

fn utf8_parts(bytes: &[u8]) -> impl Iterator<Item = (&str, PartEnd)> {
    let mut parts = bytes.utf8_chunks().peekable();
    std::iter::from_fn(move || {
        let part = parts.next()?;
        let broken = part.invalid();
        let can_go_on = || {
            let error = std::str::from_utf8(broken).err();
            error.is_some_and(|error| error.error_len().is_none())
        };
        let end = if broken.is_empty() {
            PartEnd::Nothing
        } else if parts.peek().is_none() && can_go_on() {
            PartEnd::Cut(broken.len())
        } else {
            PartEnd::Broken
        };
        Some((part.valid(), end))
    })
}

/// Gives how many bytes at the end are left.
fn decode_utf8(bytes: &[u8], is_end: bool, text: &mut String) -> usize {
    text.reserve(bytes.len());
    for (valid, end) in utf8_parts(bytes) {
        text.push_str(valid);
        match end {
            PartEnd::Nothing => {}
            PartEnd::Cut(rest) if !is_end => return rest,
            PartEnd::Broken | PartEnd::Cut(_) => text.push(char::REPLACEMENT_CHARACTER),
        }
    }
    0
}

/// Gives how many bytes at the end are left.
fn decode_utf16(bytes: &[u8], is_end: bool, unit: fn([u8; 2]) -> u16, text: &mut String) -> usize {
    let (units, odd) = bytes.as_chunks::<2>();
    let mut whole = units;
    let mut rest = odd.len();
    // The first half of a pair at the end waits for the second one.
    if !is_end
        && let Some((last, before)) = units.split_last()
        && (0xd800..0xdc00).contains(&unit(*last))
    {
        whole = before;
        rest += 2;
    }
    let decoded = char::decode_utf16(whole.iter().map(|it| unit(*it)));
    text.extend(decoded.map(|it| it.unwrap_or(char::REPLACEMENT_CHARACTER)));
    if is_end && !odd.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
        return 0;
    }
    rest
}

/// The bytes from 0x80 to 0x9f as browsers read them: the five without a letter are control characters.
const HIGH: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

/// A byte of Windows-1252; those not in the table are the characters of Unicode with their number.
pub fn windows_1252(byte: u8) -> char {
    let high = byte
        .checked_sub(0x80)
        .and_then(|at| HIGH.get(usize::from(at)));
    high.copied().unwrap_or(char::from(byte))
}
