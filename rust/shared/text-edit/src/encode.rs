//! Writes letters in the encoding of a file.

use fdash_text_model::Charset;

use crate::letters::Letters;
use crate::line_ends::LineEnd;

/// The first byte that is not the same letter in every encoding of one byte.
const UPPER: usize = 0x80;

/// Adds the bytes of a letter; `false`, and nothing is added, when the encoding has none for it.
pub(crate) fn encode(character: char, charset: &Charset, to: &mut Vec<u8>) -> bool {
    match charset {
        Charset::Utf8 => to.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes()),
        Charset::Utf16Le | Charset::Utf16Be => {
            for unit in character.encode_utf16(&mut [0; 2]) {
                to.extend(match charset {
                    Charset::Utf16Le => unit.to_le_bytes(),
                    _ => unit.to_be_bytes(),
                });
            }
        }
        Charset::OneByte(..) if character.is_ascii() => {
            to.extend(u8::try_from(character));
        }
        Charset::OneByte(_, upper) => {
            let at = upper.iter().position(|letter| *letter == character);
            let byte = at.and_then(|at| u8::try_from(at + UPPER).ok());
            to.extend(byte);
            return byte.is_some();
        }
    }
    true
}

/// The bytes of some units of a text and their letters. A letter that the encoding lacks has no bytes, as half of a letter of two
/// units has none in any encoding.
pub(crate) fn encode_all(
    units: &[u16],
    charset: &Charset,
    line_end: LineEnd,
) -> (Letters, Vec<u8>) {
    let (mut letters, mut bytes) = (Letters::default(), Vec::with_capacity(units.len()));
    for read in char::decode_utf16(units.iter().copied()) {
        let before = bytes.len();
        let is_written = match read {
            Ok('\n') => {
                let ends = line_end.characters();
                ends.iter()
                    .all(|character| encode(*character, charset, &mut bytes))
            }
            Ok(character) => encode(character, charset, &mut bytes),
            Err(_) => false,
        };
        let length = u8::try_from(bytes.len() - before).unwrap_or_default();
        match read {
            Ok(character) if is_written => letters.push(character, length),
            Ok(character) => {
                for unit in character.encode_utf16(&mut [0; 2]) {
                    letters.push_lacking(*unit);
                }
            }
            Err(half) => letters.push_lacking(half.unpaired_surrogate()),
        }
    }
    (letters, bytes)
}
