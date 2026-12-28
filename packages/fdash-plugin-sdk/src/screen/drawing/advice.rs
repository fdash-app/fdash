//! Finds parts that one line writes several times, that nobody named and that change places: what the user types would go with the place.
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

/// What a line has written in one place, in its order.
type Written<'d> = HashMap<(&'d str, At), Vec<&'d str>>;

/// Where `one` stands, when it stands there once.
fn only_place(list: &[String], one: &String) -> Option<usize> {
    let mut places = list.iter().enumerate().filter(|(_, other)| *other == one);
    let first = places.next().map(|(at, _)| at);
    first.filter(|_| places.next().is_none())
}

impl<S> Drawing<S> {
    /// The line whose parts stand in another order than before, or after another number of others, though each says the same.
    pub fn moved_since(&self, before: &Self) -> Option<At> {
        let (now, old) = (self.lines(), before.lines());
        let moved = now.into_iter().find(|(place, now)| {
            let Some(old) = old.get(place) else {
                return false;
            };
            if now.len() < 2 && old.len() < 2 {
                return false;
            }
            let (Some(now), Some(old)) = (self.shown(now), before.shown(old)) else {
                return false;
            };
            now.iter().any(|one| {
                let (now, old) = (only_place(&now, one), only_place(&old, one));
                now.is_some() && old.is_some() && now != old
            })
        });
        moved.map(|((_, at), _)| at)
    }

    fn lines(&self) -> Written<'_> {
        let mut lines = Written::new();
        for Loop { inside, at, id } in &self.loops {
            lines.entry((inside, *at)).or_default().push(id);
        }
        lines
    }

    /// What each of these parts shows; nothing when the user can do nothing in any.
    fn shown(&self, parts: &[&str]) -> Option<Vec<String>> {
        let mut has_control = false;
        let shown = parts.iter().map(|id| {
            let mut all = String::new();
            has_control |= self.says(id, &mut all);
            all
        });
        let shown = shown.collect();
        has_control.then_some(shown)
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
