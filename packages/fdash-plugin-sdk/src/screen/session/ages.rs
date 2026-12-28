//! Since which update the user interface has each element. The user acted on what they saw: something done to an element that is another
//! one by now was not meant for it.
use std::collections::HashMap;

use serde_json::{Value, json};

use crate::screen::drawing::{Drawing, text};

#[derive(Default)]
pub(super) struct Ages {
    known: HashMap<String, (String, u64)>,
    /// What the user pressed last, and the update they had then.
    pressed: Option<(Value, u64)>,
}

fn seen(message: &Value) -> u64 {
    let seen = message.get("seen").and_then(Value::as_u64);
    seen.unwrap_or_default()
}

impl Ages {
    pub fn told<S>(&mut self, drawing: &Drawing<S>, version: u64) {
        self.known.retain(|id, _| drawing.elements.contains_key(id));
        for id in drawing.elements.keys() {
            let identity = drawing.identity_of(id).unwrap_or_default();
            match self.known.get_mut(id) {
                Some((known, _)) if *known == identity => {}
                Some(age) => *age = (identity, version),
                None => {
                    self.known.insert(id.clone(), (identity, version));
                }
            }
        }
    }

    pub fn is_another<S>(
        &self,
        message: &Value,
        told: Option<&Drawing<S>>,
        newest: &Drawing<S>,
    ) -> bool {
        let id = text(message, "id");
        let now = newest.identity_of(id);
        let since = self.known.get(id).map_or(0, |(_, since)| *since);
        let old = told.and_then(|told| told.identity_of(id));
        now.is_none() || old != now || seen(message) < since
    }

    pub fn pressed(&mut self, message: &Value, version: u64) {
        self.pressed = Some((what_of(message), version));
    }

    /// The second half of a double-click: the first did what it should, so nothing is lost.
    pub fn is_repeated(&self, message: &Value) -> bool {
        let last = self.pressed.as_ref();
        last.is_some_and(|(what, version)| *what == what_of(message) && seen(message) <= *version)
    }
}

fn what_of(message: &Value) -> Value {
    let kind = text(message, "type");
    let more: &[&str] = match kind {
        "press" => &["row", "action"],
        "shortcut" => &["name"],
        "open" => &["row"],
        _ => &[],
    };
    let more: Vec<_> = more.iter().map(|name| message.get(name)).collect();
    json!([kind, text(message, "id"), more])
}
