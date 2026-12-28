//! Reads the bytes of a text file as characters: finds out their encoding, and says broken ones as U+FFFD.

use std::fmt;

use encoding_rs::Decoder;

use crate::TextEncoding;
use crate::find::{PART_BYTES, WHOLE_BYTES, of_part, of_whole};

/// The longest byte order mark.
const MARK_BYTES: usize = 3;

enum State {
    /// Too little was seen.
    Open,
    /// All that was seen of a large file is ASCII, which all encodings without a mark read alike.
    Ascii,
    Found(TextEncoding, Decoder),
}

/// Decodes a file from its beginning, piece by piece, in the encoding chosen for it or in the one it finds out. A byte order
/// mark decides, and is no part of the text. Without one, a file is UTF-8 when all of it is; of one over 2 MiB the first
/// 64 KiB with a byte over 127 decide.
pub struct TextDecoder {
    state: State,
    chosen: Option<TextEncoding>,
    /// Bytes that are not decoded yet.
    held: Vec<u8>,
}

impl fmt::Debug for TextDecoder {
    /// The decoder of the library has none.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut decoder = f.debug_struct("TextDecoder");
        decoder.field("encoding", &self.encoding());
        decoder.finish_non_exhaustive()
    }
}

impl TextDecoder {
    /// An encoding that is `chosen` holds, whatever the file says of itself. Only its own mark is left out of the text.
    pub const fn new(chosen: Option<TextEncoding>) -> Self {
        Self {
            state: State::Open,
            chosen,
            held: Vec::new(),
        }
    }

    /// `None` until enough was seen. It is UTF-8 while a large file has only ASCII, and may be another one later.
    pub const fn encoding(&self) -> Option<TextEncoding> {
        match self.state {
            State::Open => None,
            State::Ascii => Some(TextEncoding::Utf8),
            State::Found(encoding, _) => Some(encoding),
        }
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
        if matches!(self.state, State::Open) {
            self.look_at_start(is_end);
        }
        let mut text = String::new();
        while matches!(self.state, State::Ascii) && !self.held.is_empty() {
            let part = self.held.get(..PART_BYTES);
            let Some(part) = part.or(is_end.then_some(self.held.as_slice())) else {
                break;
            };
            // A character that the end of the part cuts begins the next one.
            let ascii = part.iter().take_while(|byte| byte.is_ascii()).count();
            match of_part(part) {
                Some(encoding) => self.found(encoding),
                // The file ends inside of a character.
                None if ascii == 0 => self.found(TextEncoding::Utf8),
                None => {
                    text.extend(self.held.drain(..ascii).map(char::from));
                }
            }
        }
        if let State::Found(_, decoder) = &mut self.state {
            let most = decoder.max_utf8_buffer_length(self.held.len());
            text.reserve(most.unwrap_or_default());
            // There is room for all of it, so all of it is read.
            let _ = decoder.decode_to_string(&self.held, &mut text, is_end);
            self.held.clear();
        }
        text
    }

    fn look_at_start(&mut self, is_end: bool) {
        if self.held.len() < MARK_BYTES && !is_end {
            return;
        }
        let mark = TextEncoding::of_mark(&self.held);
        let mark = mark.filter(|(named, _)| self.chosen.is_none_or(|chosen| chosen == *named));
        if let Some((_, bytes)) = mark {
            self.held.drain(..bytes);
        }
        if let Some(encoding) = self.chosen.or(mark.map(|(named, _)| named)) {
            self.found(encoding);
        } else if self.held.len() > WHOLE_BYTES {
            self.state = State::Ascii;
        } else if is_end {
            self.found(of_whole(&self.held));
        }
    }

    fn found(&mut self, encoding: TextEncoding) {
        let decoder = encoding.library().new_decoder_without_bom_handling();
        self.state = State::Found(encoding, decoder);
    }
}
