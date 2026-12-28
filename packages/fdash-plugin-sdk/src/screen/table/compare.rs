//! What rows are sorted by: numbers by their value, texts as people sort them.
use std::cmp::Ordering;

use super::super::ui::Number;

/// A value to sort by, a text or a number.
#[derive(Debug, Clone)]
pub struct SortKey(Key);

#[derive(Debug, Clone)]
enum Key {
    Nothing,
    /// The number and what of a large whole one does not fit into it.
    Number(f64, i64),
    /// Signs before numbers before letters. Digits beside each other are one number, and capitals and accents make no difference.
    Text(Vec<(u8, u64)>),
}

impl Ord for SortKey {
    fn cmp(&self, other: &Self) -> Ordering {
        let class = |key: &Key| match key {
            Key::Nothing => 0,
            Key::Number(..) => 1,
            Key::Text(_) => 2,
        };
        match (&self.0, &other.0) {
            (Key::Number(one, rest), Key::Number(other, its)) => {
                one.total_cmp(other).then(rest.cmp(its))
            }
            (Key::Text(one), Key::Text(other)) => one.cmp(other),
            (one, other) => class(one).cmp(&class(other)),
        }
    }
}

impl PartialOrd for SortKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for SortKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for SortKey {}

impl<N: Number> From<N> for SortKey {
    fn from(number: N) -> Self {
        let rest = number.rest();
        let told = number.told();
        Self(told.map_or(Key::Nothing, |told| Key::Number(told, rest)))
    }
}

impl From<&str> for SortKey {
    fn from(text: &str) -> Self {
        let mut pieces: Vec<(u8, u64)> = vec![];
        let mut is_in_number = false;
        for char in text.chars().flat_map(char::to_lowercase) {
            let digit = char.to_digit(10).map(u64::from);
            match (digit, pieces.last_mut()) {
                (Some(digit), Some((_, number))) if is_in_number => {
                    *number = number.saturating_mul(10).saturating_add(digit);
                }
                (Some(digit), _) => pieces.push((1, digit)),
                // An accent that stands by itself.
                (None, _) if ('\u{300}'..='\u{36f}').contains(&char) => {}
                (None, _) => {
                    let class = if char.is_alphabetic() { 2 } else { 0 };
                    pieces.push((class, u64::from(u32::from(without_accent(char)))));
                }
            }
            is_in_number = digit.is_some();
        }
        Self(match pieces.is_empty() {
            true => Key::Nothing,
            false => Key::Text(pieces),
        })
    }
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
