//! What the log tells the author of a screen that works, but loses what users do. Each once, as it comes again and again.
use serde_json::{Map, Value};

use crate::screen::drawing::{DETAILS, Drawing, text};

#[derive(Default)]
pub(super) struct Advice {
    told: Vec<String>,
    /// The last thing the user did that may lead to another record.
    step: u64,
}

/// Work that a handler began because the user did something with a row.
pub(super) struct Watch {
    handler: &'static str,
    step: u64,
    /// Of the details, as they were right after the handler had answered.
    records: Option<Value>,
}

impl Watch {
    pub fn answered(&mut self, now: Option<&Drawing>) {
        self.records.get_or_insert_with(|| records_of(now));
    }
}

impl Advice {
    fn has_told(&self, what: &str) -> bool {
        self.told.iter().any(|told| told == what)
    }

    fn is_first(&mut self, what: &str) -> bool {
        let is_first = !self.has_told(what);
        if is_first {
            self.told.push(what.to_owned());
        }
        is_first
    }

    /// What the parts of a drawing say, where it was not said before.
    pub fn drawn(&mut self, drawing: &Drawing) -> Vec<String> {
        let says = drawing.advice.iter();
        let new = says.filter(|(about, _)| self.is_first(about));
        new.map(|(_, advice)| advice.clone()).collect()
    }

    pub fn done(&mut self, message: &Value) {
        if !matches!(text(message, "type"), "change" | "edit") {
            let n = message.get("n").and_then(Value::as_u64);
            self.step = n.unwrap_or(self.step);
        }
    }

    /// The label of an element changes, so it wants a name.
    pub fn relabelled(
        &mut self,
        id: &str,
        told: Option<&Drawing>,
        now: &Drawing,
    ) -> Option<String> {
        if !now.is_relabelled(id, told) || !self.is_first(id) {
            return None;
        }
        let (old, new) = (told.map_or("", |told| label(told, id)), label(now, id));
        Some(format!(
            "'{old}' became '{new}' while the user used it, and what they did was dropped. Write `.key(...)` before it when it is the \
             same element with another label"
        ))
    }

    pub fn watch(&self, message: &Value) -> Option<Watch> {
        let handler = match text(message, "type") {
            "cursor" => "on_cursor",
            "select" => "on_select",
            "open" => "on_open",
            _ => return None,
        };
        let step = self.step;
        Some(Watch {
            handler,
            step,
            records: None,
        })
    }

    /// Whether it still matters: the user has done nothing else since.
    pub fn waits_for(&self, watch: &Watch) -> bool {
        self.step == watch.step && !self.has_told("late")
    }

    /// The user did something with a row, but it had an effect on the details only after a wait. Until then the user typed into those
    /// before.
    pub fn late(&mut self, watch: &Watch, now: Option<&Drawing>) -> Option<String> {
        if now.is_none()
            || watch
                .records
                .as_ref()
                .is_none_or(|old| *old == records_of(now))
        {
            return None;
        }
        self.is_first("late");
        let handler = watch.handler;
        Some(format!(
            "{handler} waited for something before it changed what the details are about, so what is typed meanwhile is stored in the \
             record before. Change it first, then wait"
        ))
    }

    /// Typing changed what the details are about, so the field the user is in went away.
    pub fn typed(
        &mut self,
        messages: &[Value],
        before: Option<&Drawing>,
        now: Option<&Drawing>,
    ) -> Option<String> {
        let first = messages.first()?;
        let id = text(first, "id");
        let is_same = |one: &Value| text(one, "type") == "change" && text(one, "id") == id;
        if !messages.iter().all(is_same) || self.has_told("key") {
            return None;
        }
        let (before, now) = (before?, now?);
        let mut inside = id.as_bytes().windows(DETAILS.len());
        let split = inside.position(|part| part == DETAILS.as_bytes())?;
        let field = before.element(id)?;
        if now.has(id) {
            return None;
        }
        let details = id.get(..split + DETAILS.len())?;
        let is_there = now.elements().any(|(other, one)| {
            other.starts_with(details)
                && one.get("type") == field.get("type")
                && label(now, other) == label(before, id)
        });
        if !is_there {
            return None;
        }
        self.is_first("key");
        let label = label(before, id);
        Some(format!(
            "What the details are about changed while '{label}' was typed into, so the user lost the field. Take a key that nobody edits, \
             not a name or a path that is made from one"
        ))
    }
}

fn label<'a>(drawing: &'a Drawing, id: &str) -> &'a str {
    let element = drawing.element(id);
    element.map_or("", |element| text(element, "label"))
}

/// What all details are of.
fn records_of(drawing: Option<&Drawing>) -> Value {
    let mut all = Map::new();
    for (id, element) in drawing.into_iter().flat_map(Drawing::elements) {
        let record = match text(element, "type") {
            "details" => element.get("record"),
            _ => continue,
        };
        all.insert(id.to_owned(), record.cloned().unwrap_or_default());
    }
    all.into()
}
