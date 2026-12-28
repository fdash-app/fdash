//! Since which update the user interface has each element. The user acted on what they saw: something done to an element that is another
//! one by now was not meant for it.
use serde_json::{Value, json};

use crate::screen::by_name::ByName;
use crate::screen::drawing::{Drawing, text};

#[derive(Default)]
pub(super) struct Ages {
    known: ByName<(String, u64)>,
    /// What the user pressed last, and the update they had then.
    pressed: Option<(Value, u64)>,
    /// The first update about the file that a viewer shows now.
    of_file: u64,
    /// The field of the file before whose text was refused last.
    refused: Option<String>,
}

fn seen(message: &Value) -> u64 {
    let seen = message.get("seen").and_then(Value::as_u64);
    seen.unwrap_or_default()
}

impl Ages {
    pub fn told(&mut self, drawing: &Drawing, version: u64) {
        let mut known = ByName::default();
        for (id, _) in drawing.elements() {
            let identity = drawing.identity_of(id).unwrap_or_default();
            let since = match self.known.get(id) {
                Some((old, since)) if *old == identity => *since,
                _ => version,
            };
            known.put(id, (identity, since));
        }
        self.known = known;
    }

    pub fn is_another(&self, message: &Value, told: Option<&Drawing>, newest: &Drawing) -> bool {
        let id = text(message, "id");
        let now = newest.identity_of(id);
        let since = self.known.get(id).map_or(0, |(_, since)| *since);
        let old = told.and_then(|told| told.identity_of(id));
        now.is_none() || old != now || seen(message) < since
    }

    /// A viewer went to another file, which the update `version` will be the first to show.
    pub fn stepped(&mut self, version: u64) {
        self.of_file = version;
        self.refused = None;
    }

    /// What the user did to something of the file before. What belongs to the user counts, and so does what may only step: whoever steps
    /// fast presses before they see the next file.
    pub fn is_for_file_before(&self, message: &Value, drawing: &Drawing) -> bool {
        if seen(message) >= self.of_file || drawing.is_of_user(text(message, "id")) {
            return false;
        }
        match text(message, "type") {
            "change" | "submit" | "edit" | "paste" | "select" => true,
            "press" => drawing.is_grave(message),
            _ => false,
        }
    }

    /// Whether the user has to hear that it did not count. The Enter after a refused text says nothing more.
    pub fn is_news(&mut self, message: &Value) -> bool {
        let id = text(message, "id");
        match text(message, "type") {
            "submit" => return self.refused.as_deref() != Some(id),
            "change" => self.refused = Some(id.to_owned()),
            _ => {}
        }
        true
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
