//! Names what details are about, for the ids of what stands in them: another key is always another name.
use serde_json::json;

use crate::screen::wire::json_text;

/// What details are about: the key of a row, or of all rows they are for together, in any order.
pub struct About(Vec<String>, bool);

impl<T: ToString + ?Sized> From<&T> for About {
    fn from(key: &T) -> Self {
        Self(vec![key.to_string()], false)
    }
}

impl About {
    /// Of several rows together.
    pub fn all(keys: impl IntoIterator<Item = impl ToString>) -> Self {
        let mut keys: Vec<_> = keys.into_iter().map(|key| key.to_string()).collect();
        keys.sort_unstable();
        Self(keys, true)
    }
}

/// Longer ones do not stand in the ids of elements: many selected rows make one of any length.
const LONGEST: usize = 200;
/// One that was forgotten is another one when it comes back, so what was typed for it before is refused, never misplaced.
const MOST_KNOWN: usize = 50;

#[derive(Default)]
pub(crate) struct KeyNames {
    /// The last one used stands at the end.
    known: Vec<(String, u64)>,
    last: u64,
}

impl KeyNames {
    pub fn name_of(&mut self, About(keys, are_many): &About) -> String {
        let text = match keys.first() {
            Some(key) if !are_many => json_text(&json!(key)),
            _ => json_text(&json!(keys)),
        };
        if text.encode_utf16().count() <= LONGEST {
            return text;
        }
        let known = self.known.iter().position(|(known, _)| *known == text);
        let number = match known {
            Some(at) => self.known.remove(at).1,
            None => {
                self.last += 1;
                self.last
            }
        };
        self.known.push((text, number));
        if self.known.len() > MOST_KNOWN {
            self.known.remove(0);
        }
        format!("#{number}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_one_record_by_its_key_and_many_by_a_number() {
        let mut names = KeyNames::default();
        assert_eq!(names.name_of(&"dune".into()), "\"dune\"");
        assert_eq!(names.name_of(&About::all(["b", "a"])), "[\"a\",\"b\"]");
        let long = |from: u32| About::all((from..from + 100).map(|key| key.to_string()));
        assert_eq!(names.name_of(&long(0)), "#1");
        assert_eq!(names.name_of(&long(1)), "#2");
        assert_eq!(names.name_of(&long(0)), "#1");
        for from in 2..60 {
            names.name_of(&long(from));
        }
        assert_ne!(names.name_of(&long(1)), "#2");
    }
}
