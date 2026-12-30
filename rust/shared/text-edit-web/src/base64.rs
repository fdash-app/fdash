//! The bytes of a step as the contract has them. Of our own, as a crate for it would go to every browser.

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BITS: usize = 6;

pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let byte = |at: usize| u32::from(three.get(at).copied().unwrap_or_default());
        let group = byte(0) << 16 | byte(1) << 8 | byte(2);
        for at in 0..4 {
            let digit = (group >> (BITS * (3 - at))) as usize % DIGITS.len();
            let digit = DIGITS.get(digit).filter(|_| at <= three.len());
            text.push(digit.map_or('=', |digit| char::from(*digit)));
        }
    }
    text
}

/// Nothing for a text that is no whole base64.
pub(crate) fn decode(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (fours, rest) = text.as_bytes().as_chunks::<4>();
    let last = fours.len().checked_sub(1);
    for (at, four) in fours.iter().enumerate() {
        let padding = four
            .iter()
            .rev()
            .take_while(|digit| **digit == b'=')
            .count();
        if padding > 2 || (padding > 0 && Some(at) != last) {
            return None;
        }
        let mut group = 0;
        for digit in four.iter().take(4 - padding) {
            group = group << BITS | value(*digit)?;
        }
        let [_, own @ ..] = (group << (BITS * padding)).to_be_bytes();
        bytes.extend(own.iter().take(3 - padding));
    }
    rest.is_empty().then_some(bytes)
}

fn value(digit: u8) -> Option<u32> {
    Some(match digit {
        b'A'..=b'Z' => u32::from(digit - b'A'),
        b'a'..=b'z' => u32::from(digit - b'a') + 26,
        b'0'..=b'9' => u32::from(digit - b'0') + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn writes_and_reads_any_bytes() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(encode(bytes.as_bytes()), text);
        }
        let all: Vec<u8> = (0..=u8::MAX).collect();
        for length in 0..=all.len() {
            let part = all.get(..length).unwrap_or_default();
            assert_eq!(decode(&encode(part)).as_deref(), Some(part));
        }
        for wrong in ["Zg", "Zg==Zg==", "Z===", "Zm8*"] {
            assert_eq!(decode(wrong), None, "{wrong}");
        }
    }
}
