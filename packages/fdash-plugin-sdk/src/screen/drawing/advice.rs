//! Finds parts of a loop that nobody named and that change places: what the user types would go with the place.
use std::collections::HashMap;

use serde_json::Value;

use super::{At, Drawing, text};

/// A part that is known only by the line that wrote it and how often that has.
#[derive(Clone)]
pub(crate) struct Loop {
    inside: String,
    at: At,
    id: String,
}

impl Loop {
    pub fn new(inside: &str, at: At, id: &str) -> Self {
        let (inside, id) = (inside.to_owned(), id.to_owned());
        Self { inside, at, id }
    }
}

type Rounds = HashMap<(String, At), Vec<String>>;

/// Where `one` stands, when it stands there once.
fn only_place(list: &[String], one: &String) -> Option<usize> {
    let mut places = list.iter().enumerate().filter(|(_, other)| *other == one);
    let first = places.next().map(|(at, _)| at);
    first.filter(|_| places.next().is_none())
}

impl<S> Drawing<S> {
    /// The line of a loop whose parts stand in another order than before, though each says the same.
    pub fn moved_since(&self, before: &Self) -> Option<At> {
        let old = before.rounds();
        let moved = self.rounds().into_iter().find(|(place, now)| {
            let Some(old) = old.get(place) else {
                return false;
            };
            now.iter().any(|one| {
                let (now, old) = (only_place(now, one), only_place(old, one));
                now.is_some() && old.is_some() && now != old
            })
        });
        moved.map(|((_, at), _)| at)
    }

    /// What each round of a loop shows, for those in which the user does something.
    fn rounds(&self) -> Rounds {
        let mut lines: HashMap<_, Vec<&Loop>> = HashMap::new();
        for part in &self.loops {
            let place = (part.inside.as_str(), part.at);
            lines.entry(place).or_default().push(part);
        }
        let several = lines.into_iter().filter(|(_, parts)| parts.len() > 1);
        let shown = several.filter_map(|((inside, at), parts)| {
            let mut has_control = false;
            let shown = parts.into_iter().map(|part| {
                let mut all = String::new();
                has_control |= self.says(&part.id, &mut all);
                all
            });
            let shown: Vec<_> = shown.collect();
            has_control.then(|| ((inside.to_owned(), at), shown))
        });
        shown.collect()
    }

    /// Adds what is to be read in a part; answers whether the user can do something there.
    fn says(&self, id: &str, all: &mut String) -> bool {
        let Some(element) = self.elements.get(id) else {
            return false;
        };
        for name in ["label", "title", "text"] {
            all.push('\n');
            all.push_str(text(element, name));
        }
        if let Some(value) = element.get("value") {
            all.push_str(&value.to_string());
        }
        let children = element.get("children").and_then(Value::as_array);
        let mut has_control = matches!(
            text(element, "type"),
            "button" | "textField" | "checkbox" | "select" | "filter"
        );
        for child in children.into_iter().flatten().filter_map(Value::as_str) {
            has_control |= self.says(child, all);
        }
        has_control
    }
}
