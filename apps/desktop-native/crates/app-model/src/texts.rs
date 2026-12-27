//! The words of the app in the user's language, by the keys the web app has too (`shared/texts.json`).

use std::collections::HashMap;

use fdash_json::Json;

use fdash_text_model::count;

#[derive(Debug, Clone, Default)]
pub struct Texts(HashMap<String, String>);

/// What goes into a text's `{{name}}` places.
pub type Values<'a> = &'a [(&'a str, &'a str)];

impl Texts {
    pub fn read(json: &Json) -> Self {
        let entries = json.as_object().into_iter().flatten();
        let texts = entries.filter_map(|(key, value)| {
            let key = key.to_string_lossy().into_owned();
            Some((key, value.as_text()?.to_string_lossy().into_owned()))
        });
        Self(texts.collect())
    }

    /// The text of a key; the key itself when there is none, so that a gap is seen.
    pub fn get(&self, key: &str) -> String {
        self.find(key).unwrap_or(key).to_owned()
    }

    pub fn find(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn fill(&self, key: &str, values: Values<'_>) -> String {
        let mut text = self.get(key);
        for (name, value) in values {
            text = text.replace(&format!("{{{{{name}}}}}"), value);
        }
        text
    }

    /// The form of a text for a number, which it may name as `count` or, with thousands apart, `formatted`.
    pub fn plural(&self, key: &str, number: u64, values: Values<'_>) -> String {
        let form = if number == 1 { "one" } else { "other" };
        let (plain, formatted) = (number.to_string(), count(number));
        let mut all = vec![("count", plain.as_str()), ("formatted", formatted.as_str())];
        all.extend_from_slice(values);
        self.fill(&format!("{key}_{form}"), &all)
    }
}
