//! What the user sees after some updates, found by its labels.
use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use super::options::Room;
use super::texts::{listed, name_of, texts_of};
use crate::screen::drawing::{ROOT, text};
use crate::screen::limits::ROWS_AT_ONCE;

const FIELDS: [&str; 4] = ["textField", "checkbox", "select", "filter"];

#[derive(Default)]
pub(super) struct Shown {
    elements: HashMap<String, Value>,
    rows: HashMap<String, BTreeMap<u64, Value>>,
    pub room: Room,
}

pub(super) fn list<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    value
        .get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn is_on(element: &Value, name: &str) -> bool {
    element.get(name) == Some(&Value::Bool(true))
}

fn count_of(table: &Value) -> u64 {
    table
        .get("rowCount")
        .and_then(Value::as_u64)
        .unwrap_or_default()
}

impl Shown {
    pub fn take(&mut self, update: &Value) {
        if is_on(update, "whole") {
            self.elements.clear();
        }
        for element in list(update, "elements") {
            self.elements
                .insert(text(element, "id").to_owned(), element.clone());
        }
        for id in list(update, "removed").filter_map(Value::as_str) {
            self.elements.remove(id);
        }
        for some in list(update, "rows") {
            let known = self.rows.entry(text(some, "table").to_owned()).or_default();
            let from = some.get("from").and_then(Value::as_u64).unwrap_or_default();
            known.extend((from..).zip(list(some, "rows").cloned()));
        }
    }

    /// From the top down.
    fn all(&self) -> Vec<&Value> {
        self.below(ROOT)
    }

    fn below(&self, id: &str) -> Vec<&Value> {
        let Some(element) = self.elements.get(id) else {
            return vec![];
        };
        let nothing = Value::Null;
        let within = |name: &str| element.get(name).unwrap_or(&nothing);
        let (details, empty) = (within("details"), within("empty"));
        let ids: Vec<&Value> = match (text(element, "type"), self.room) {
            ("byRoom", Room::Wide) => list(element, "wide").collect(),
            ("byRoom", Room::Narrow) => list(element, "narrow").collect(),
            _ => list(element, "main")
                .chain(list(details, "actions"))
                .chain(list(details, "children"))
                .chain(list(element, "actions"))
                .chain(list(element, "children"))
                .chain(list(element, "menu"))
                .chain(list(empty, "children"))
                .collect(),
        };
        let own = (text(element, "type") != "byRoom").then_some(element);
        let inside = ids.into_iter().filter_map(Value::as_str);
        own.into_iter()
            .chain(inside.flat_map(|id| self.below(id)))
            .collect()
    }

    pub fn texts(&self) -> Vec<String> {
        let texts = self.all().into_iter().flat_map(|element| {
            let rows = self.rows_in(element).into_iter();
            let cells = rows.flat_map(|row| list(row, "cells")).flat_map(texts_of);
            texts_of(element).into_iter().chain(cells)
        });
        texts.filter(|text| !text.is_empty()).collect()
    }

    /// The only one of a kind with this name; without a name the only one of the kind.
    #[track_caller]
    fn only(&self, what: &str, name: &str, is_it: impl Fn(&Value) -> bool) -> &Value {
        let alike: Vec<_> = self.all().into_iter().filter(|one| is_it(one)).collect();
        let named = |one: &&&Value| name.is_empty() || name_of(one) == name;
        let found: Vec<_> = alike.iter().filter(named).collect();
        match found.as_slice() {
            [one] => one,
            [] => {
                let there = listed(alike.iter().map(|one| name_of(one)));
                panic!("The screen has no {what} '{name}', but {there}")
            }
            _ => panic!("The screen has more than one {what} '{name}'"),
        }
    }

    #[track_caller]
    pub fn element(&self, kind: &str, name: &str) -> &Value {
        self.only(kind, name, |one| text(one, "type") == kind)
    }

    /// The id of a field that the user can change.
    #[track_caller]
    pub fn field(&self, label: &str) -> &str {
        let field = self.only("field", label, |one| FIELDS.contains(&text(one, "type")));
        if is_on(field, "disabled") {
            panic!("The field '{label}' is disabled");
        }
        text(field, "id")
    }

    #[track_caller]
    pub fn press(&self, label: &str) -> Value {
        let button = self.element("button", label);
        if is_on(button, "disabled") {
            panic!("The button '{label}' is disabled");
        }
        json!({ "type": "press", "id": button.get("id") })
    }

    /// What fdash itself does with a text at a press or an Enter, of which the screen hears nothing.
    pub fn act_at(&self, message: &Value) -> Option<Value> {
        let is_it =
            matches!(text(message, "type"), "press" | "submit") && message.get("row").is_none();
        let element = is_it.then(|| self.elements.get(text(message, "id")))??;
        element.get("act").cloned()
    }

    /// What the keys of a shortcut do now: what an element with its name does, else what the screen does itself. `None`: they put the
    /// focus into a field, of which the plugin hears nothing.
    #[track_caller]
    pub fn shortcut(&self, name: &str) -> Option<Value> {
        let (has_dialog, in_front) = self.for_keys();
        let own = in_front.iter().find(|one| text(one, "shortcut") == name);
        if let Some(element) = own {
            let is_off = is_on(element, "disabled") || is_on(element, "busy");
            let id = element.get("id");
            return match text(element, "type") {
                _ if is_off => panic!("The shortcut '{name}' does nothing now"),
                "textField" => None,
                "checkbox" => {
                    let value = !is_on(element, "value");
                    Some(json!({ "type": "change", "id": id, "value": value }))
                }
                _ => Some(json!({ "type": "press", "id": id })),
            };
        }
        let own: Vec<_> = self.own_shortcuts().filter(|_| !has_dialog).collect();
        if own.contains(&name) {
            return Some(json!({ "type": "shortcut", "id": ROOT, "name": name }));
        }
        let there = in_front.iter().map(|one| text(one, "shortcut"));
        let there = listed(there.filter(|name| !name.is_empty()).chain(own));
        panic!("The screen has no shortcut '{name}', but {there}")
    }

    /// What the same keys do when they are held and said again; mostly nothing.
    pub fn held_shortcut(&self, name: &str) -> Option<Value> {
        let (has_dialog, in_front) = self.for_keys();
        let own = in_front.iter().find(|one| text(one, "shortcut") == name);
        if let Some(element) = own {
            // A field that repeats does that with its Enter.
            let is_off = is_on(element, "disabled")
                || is_on(element, "busy")
                || text(element, "type") == "textField";
            let press = json!({ "type": "press", "id": element.get("id"), "held": true });
            return (is_on(element, "repeats") && !is_off).then_some(press);
        }
        let mut repeats = list(self.elements.get(ROOT)?, "repeats");
        let is_own = !has_dialog && repeats.any(|one| one == name);
        is_own.then(|| json!({ "type": "shortcut", "id": ROOT, "name": name, "held": true }))
    }

    /// What Enter in a field does when it is held and said again; mostly nothing.
    pub fn held_submit(&self, label: &str) -> Option<Value> {
        let all = self.all();
        let field = all
            .iter()
            .find(|one| text(one, "type") == "textField" && text(one, "label") == label)?;
        let is_again = is_on(field, "repeats") && !is_on(field, "disabled");
        is_again.then(|| json!({ "type": "submit", "id": field.get("id"), "held": true }))
    }

    /// Whether a dialog is open, and what is not covered by it.
    fn for_keys(&self) -> (bool, Vec<&Value>) {
        let all = self.all();
        let dialog = all.iter().rfind(|one| text(one, "type") == "dialog");
        match dialog.map(|dialog| self.below(text(dialog, "id"))) {
            Some(below) => (true, below),
            None => (false, all),
        }
    }

    fn own_shortcuts(&self) -> impl Iterator<Item = &str> {
        let root = self.elements.get(ROOT).into_iter();
        root.flat_map(|root| list(root, "shortcuts"))
            .filter_map(Value::as_str)
    }

    /// One that is used but not in the manifest, so it has no keys.
    pub fn unknown_shortcut(&self, declared: &[String]) -> Option<&str> {
        let used = self.elements.values().map(|one| text(one, "shortcut"));
        let mut used = used
            .chain(self.own_shortcuts())
            .filter(|name| !name.is_empty());
        // fdash has keys of its own for these.
        used.find(|name| {
            !["undo", "redo", "done"].contains(name) && !declared.iter().any(|one| one == name)
        })
    }

    /// Whether `focus` finds a field or a text with the key.
    pub fn has_field(&self, key: &str) -> bool {
        self.all().into_iter().any(|one| {
            let kind = text(one, "type");
            let can_have = FIELDS.contains(&kind) && kind != "filter" && is_on(one, "keyed");
            let is_free = kind == "textView" || can_have && !is_on(one, "disabled");
            is_free && text(one, "key") == key
        })
    }

    #[track_caller]
    pub fn splitter(&self, label: &str) -> &str {
        let is_kept = |one: &Value| text(one, "type") == "splitter" && one.get("value").is_some();
        text(self.only("splitter with a value", label, is_kept), "id")
    }

    /// What closes: what has this title, else what is in front.
    #[track_caller]
    pub fn in_front(&self, title: &str) -> &str {
        let title_of = |one: &Value| match one.get("details") {
            Some(details) => text(details, "title").to_owned(),
            None => name_of(one).to_owned(),
        };
        let all = self.all();
        for kinds in [["dialog", ""], ["details", "split"], ["panel", ""]] {
            let found = all.iter().rfind(|one| {
                let kind = text(one, "type");
                let is_open = kind != "split" || one.get("details").is_some();
                let is_it = title.is_empty() || title_of(one) == title;
                kinds.contains(&kind) && is_open && is_it
            });
            if let Some(found) = found {
                return text(found, "id");
            }
        }
        panic!("No dialog, details or panel '{title}' is open")
    }

    pub fn rows_in(&self, table: &Value) -> Vec<&Value> {
        let rows = self.rows.get(text(table, "id")).into_iter().flatten();
        let rows = rows.take_while(|(at, _)| **at < count_of(table));
        rows.map(|(_, row)| row).collect()
    }

    /// The rows that a user who scrolls would ask for.
    pub fn missing_rows(&self) -> Vec<Value> {
        let tables = self
            .all()
            .into_iter()
            .filter(|one| text(one, "type") == "table");
        let missing = tables.filter_map(|table| {
            let most = u64::try_from(ROWS_AT_ONCE).unwrap_or(u64::MAX);
            let count = count_of(table).min(most);
            let known = u64::try_from(self.rows_in(table).len()).unwrap_or(u64::MAX);
            let id = table.get("id");
            (known < count).then(|| json!({ "type": "rows", "id": id, "from": 0, "count": count }))
        });
        missing.collect()
    }
}
