//! Finds parts that one line writes several times, that nobody named and that change places: what the user types would go with the place.
use serde_json::Value;

use super::{At, Drawing, text};
use crate::screen::by_name::ByName;
use crate::screen::wire::json_text;

/// A part that is known only by the line that wrote it and how often that has.
#[derive(Clone)]
pub(crate) struct Loop {
    /// The id of the first part that the line wrote in this place.
    pub first: String,
    pub at: At,
    pub id: String,
}

/// Where `one` stands, when it stands there once.
fn only_place(list: &[String], one: &String) -> Option<usize> {
    let mut places = list.iter().enumerate().filter(|(_, other)| *other == one);
    let first = places.next().map(|(at, _)| at);
    first.filter(|_| places.next().is_none())
}

impl Drawing {
    /// The line whose parts stand in another order than before, or after another number of others, though each says the same.
    pub fn moved_since(&self, before: &Self) -> Option<At> {
        let (now, old) = (self.lines(), before.lines());
        let moved = now.iter().find(|(first, now)| {
            let Some(old) = old.get(first) else {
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
        let (first, _) = moved?;
        let mut loops = self.loops.iter();
        loops.find(|one| one.first == first).map(|one| one.at)
    }

    /// What each line has written in one place, in its order.
    fn lines(&self) -> ByName<Vec<&str>> {
        let mut lines = ByName::<Vec<&str>>::default();
        for one in &self.loops {
            lines.of(&one.first).push(&one.id);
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
        let Some(element) = self.element(id) else {
            return false;
        };
        for name in ["label", "title", "text"] {
            all.push('\n');
            all.push_str(text(element, name));
        }
        if let Some(value) = element.get("value") {
            all.push_str(&json_text(value));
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
