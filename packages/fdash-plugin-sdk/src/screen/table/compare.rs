//! What rows are sorted by: numbers by their value, texts as people sort them.
use super::super::ui::Number;

/// A value to sort by, a text or a number: bytes that stand in the order of the values, one for most letters. First the class, so
/// nothing goes before numbers and these before texts.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SortKey(Box<[u8]>);

const NUMBER: u8 = 1;
const TEXT: u8 = 2;
/// Of the pieces of a text: signs before numbers before letters, which begin with a larger byte by themselves.
const SIGN: u8 = 1;
const DIGITS: u8 = 2;

impl<N: Number> From<N> for SortKey {
    fn from(number: N) -> Self {
        let rest = number.rest();
        number
            .told()
            .map_or_else(Self::default, |told| of_number(told, rest))
    }
}

/// `rest`: what of a large whole number does not fit into `told`.
fn of_number(told: f64, rest: i64) -> SortKey {
    let bits = told.to_bits();
    // The order of `total_cmp`: the sign turned, and all else too where it is less than nothing.
    let bits = match told.is_sign_negative() {
        true => !bits,
        false => bits ^ (1 << 63),
    };
    let mut key = vec![NUMBER];
    key.extend(bits.to_be_bytes());
    if rest != 0 {
        key.push(if rest < 0 { 0 } else { 2 });
        key.extend(rest.to_be_bytes());
    } else {
        key.push(1);
    }
    SortKey(key.into())
}

impl From<&str> for SortKey {
    /// Digits beside each other are one number, and capitals and accents make no difference.
    fn from(text: &str) -> Self {
        let mut key = Vec::with_capacity(text.len() + 1);
        key.push(TEXT);
        let mut number = None;
        for char in text.chars().flat_map(char::to_lowercase) {
            if let Some(digit) = char.to_digit(10) {
                let before = number.unwrap_or(0_u64);
                number = Some(before.saturating_mul(10).saturating_add(digit.into()));
                continue;
            }
            end_number(&mut key, number.take());
            // An accent that stands by itself.
            if ('\u{300}'..='\u{36f}').contains(&char) {
                continue;
            }
            if !char.is_alphabetic() {
                key.push(SIGN);
            }
            key.extend(without_accent(char).encode_utf8(&mut [0; 4]).bytes());
        }
        end_number(&mut key, number);
        match key.len() {
            1 => Self::default(),
            _ => Self(key.into()),
        }
    }
}

/// A number with more digits is a larger one.
fn end_number(key: &mut Vec<u8>, number: Option<u64>) {
    let Some(number) = number else { return };
    let bytes = number.to_be_bytes();
    let bytes = bytes.iter().skip_while(|byte| **byte == 0);
    key.push(DIGITS);
    let at = key.len();
    key.extend(bytes);
    let count = key.len() - at;
    key.insert(at, u8::try_from(count).unwrap_or_default());
}

impl From<String> for SortKey {
    fn from(text: String) -> Self {
        text.as_str().into()
    }
}

impl From<&String> for SortKey {
    fn from(text: &String) -> Self {
        text.as_str().into()
    }
}

/// The letters of the languages of Europe with what they are sorted as; other ones by their place in Unicode.
const ACCENTS: [(char, &str); 20] = [
    ('a', "àáâãäåāăąǎ"),
    ('c', "çćĉċč"),
    ('d', "ďđ"),
    ('e', "èéêëēĕėęě"),
    ('g', "ĝğġģ"),
    ('h', "ĥħ"),
    ('i', "ìíîïĩīĭįı"),
    ('j', "ĵ"),
    ('k', "ķ"),
    ('l', "ĺļľŀł"),
    ('n', "ñńņňŉ"),
    ('o', "òóôõöøōŏő"),
    ('r', "ŕŗř"),
    ('s', "śŝşšș"),
    ('t', "ţťŧț"),
    ('u', "ùúûüũūŭůűų"),
    ('w', "ŵ"),
    ('y', "ýÿŷ"),
    ('z', "źżž"),
    ('i', "ǐ"),
];

fn without_accent(char: char) -> char {
    if char.is_ascii() {
        return char;
    }
    let known = ACCENTS.iter().find(|(_, all)| all.contains(char));
    known.map_or(char, |(base, _)| *base)
}

#[cfg(test)]
mod tests {
    use super::SortKey;

    fn sorted<const N: usize>(mut texts: [&str; N]) -> [&str; N] {
        texts.sort_by_key(|text| SortKey::from(*text));
        texts
    }

    #[test]
    fn sorts_texts_as_people_do() {
        assert_eq!(
            sorted([
                "Track 10", "track 2", "_first", "Žluť", "", "zebra", "Élan", "elan 2"
            ]),
            [
                "", "_first", "Élan", "elan 2", "track 2", "Track 10", "zebra", "Žluť"
            ]
        );
        assert_eq!(sorted(["b", "1b", " b", "a"]), [" b", "1b", "a", "b"]);
    }

    #[test]
    fn sorts_numbers_by_their_value_after_nothing() {
        let mut numbers = [Some(10), None, Some(-3), Some(2)];
        numbers.sort_by_key(|number: &Option<i32>| SortKey::from(*number));
        assert_eq!(numbers, [None, Some(-3), Some(2), Some(10)]);
        let large = |past: u64| SortKey::from(9_007_199_254_740_992 + past);
        assert!(large(0) < large(1) && large(1) < large(2));
        assert_eq!(SortKey::from("É"), SortKey::from("e\u{301}"));
    }
}
