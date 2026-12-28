//! What the log tells the author of a screen that works, but loses what users do. Each once, as it comes again and again.
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::screen::drawing::{DETAILS, Drawing, text};

#[derive(Default)]
pub(super) struct Advice {
    told: HashSet<String>,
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
    pub fn answered<S>(&mut self, now: Option<&Drawing<S>>) {
        self.records.get_or_insert_with(|| records_of(now));
    }
}

impl Advice {
    pub fn done(&mut self, message: &Value) {
        if !matches!(text(message, "type"), "change" | "edit") {
            let n = message.get("n").and_then(Value::as_u64);
            self.step = n.unwrap_or(self.step);
        }
    }

    /// The label of an element changes, so it wants a name.
    pub fn relabelled<S>(
        &mut self,
        id: &str,
        told: Option<&Drawing<S>>,
        now: &Drawing<S>,
    ) -> Option<String> {
        if !now.is_relabelled(id, told) || !self.told.insert(id.to_owned()) {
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
        self.step == watch.step && !self.told.contains("late")
    }

    /// The user did something with a row, but it had an effect on the details only after a wait. Until then the user typed into those
    /// before.
    pub fn late<S>(&mut self, watch: &Watch, now: Option<&Drawing<S>>) -> Option<String> {
        if now.is_none()
            || watch
                .records
                .as_ref()
                .is_none_or(|old| *old == records_of(now))
        {
            return None;
        }
        self.told.insert("late".to_owned());
        let handler = watch.handler;
        Some(format!(
            "{handler} waited for something before it changed what the details are about, so what is typed meanwhile is stored in the \
             record before. Change it first, then wait"
        ))
    }

    /// Typing changed what the details are about, so the field the user is in went away.
    pub fn typed<S>(
        &mut self,
        messages: &[Value],
        before: Option<&Drawing<S>>,
        now: Option<&Drawing<S>>,
    ) -> Option<String> {
        let first = messages.first()?;
        let id = text(first, "id");
        let is_same = |one: &Value| text(one, "type") == "change" && text(one, "id") == id;
        if !messages.iter().all(is_same) || self.told.contains("key") {
            return None;
        }
        let (before, now) = (before?, now?);
        let (split, _) = id.split_once(DETAILS)?;
        let field = before.elements.get(id)?;
        if now.elements.contains_key(id) {
            return None;
        }
        let details = format!("{split}{DETAILS}");
        let is_there = now.elements.iter().any(|(other, one)| {
            other.starts_with(&details)
                && one.get("type") == field.get("type")
                && label(now, other) == label(before, id)
        });
        if !is_there {
            return None;
        }
        self.told.insert("key".to_owned());
        let label = label(before, id);
        Some(format!(
            "What the details are about changed while '{label}' was typed into, so the user lost the field. Take a key that nobody edits, \
             not a name or a path that is made from one"
        ))
    }
}

fn label<'a, S>(drawing: &'a Drawing<S>, id: &str) -> &'a str {
    let element = drawing.elements.get(id);
    element.map_or("", |element| text(element, "label"))
}

/// What all details are of.
fn records_of<S>(drawing: Option<&Drawing<S>>) -> Value {
    let mut all = vec![];
    for (id, element) in drawing.into_iter().flat_map(|drawing| &drawing.elements) {
        let record = match text(element, "type") {
            "details" => element.get("record"),
            "split" => element.get("details").and_then(|of| of.get("record")),
            _ => continue,
        };
        all.push((id, record));
    }
    all.sort_by_key(|(id, _)| *id);
    json!(all)
}
