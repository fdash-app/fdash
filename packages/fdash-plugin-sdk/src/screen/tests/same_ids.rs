//! Compares screens whose elements have other ids: each id of one is always the same one of the other.
use std::collections::HashMap;

use serde_json::{Map, Value};

/// Where the ids of other elements stand in an element.
const HOLD_IDS: [&str; 5] = ["children", "actions", "menu", "wide", "narrow"];
/// Objects in an element that hold ids too.
const HOLD_MORE: [&str; 1] = ["empty"];

#[derive(Default)]
pub struct Screen(HashMap<String, Value>);

impl Screen {
    pub fn take(&mut self, update: &Value) {
        if update.get("whole").is_some() {
            self.0.clear();
        }
        for element in list(update, "elements") {
            self.0.insert(id_of(element), element.clone());
        }
        for id in list(update, "removed") {
            self.0.remove(id.as_str().unwrap());
        }
    }
}

fn list<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    value
        .get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn id_of(element: &Value) -> String {
    element["id"].as_str().unwrap().to_owned()
}

/// Every list of ids in an element. Only `details` and `empty` hold objects with more of them; the `actions` of a row are objects.
fn ids_in(element: &Value) -> Vec<Vec<String>> {
    let more = HOLD_MORE.iter().filter_map(|name| element.get(name));
    let all = [element].into_iter().chain(more);
    let lists = all.flat_map(|one| HOLD_IDS.iter().map(move |name| list(one, name)));
    let mut ids: Vec<Vec<String>> = lists
        .map(|ids| ids.filter_map(Value::as_str).map(str::to_owned).collect())
        .collect();
    ids.push(
        element
            .get("header")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .into_iter()
            .collect(),
    );
    ids
}

#[derive(Default)]
pub struct SameIds {
    to_rust: HashMap<String, String>,
    to_shared: HashMap<String, String>,
}

impl SameIds {
    /// Learns which ids belong together, from the top of both screens down.
    pub fn learn(&mut self, shared: &Screen, rust: &Screen) {
        self.pair("root", "root", shared, rust);
    }

    fn pair(&mut self, one: &str, other: &str, shared: &Screen, rust: &Screen) {
        let known = self
            .to_rust
            .entry(one.to_owned())
            .or_insert(other.to_owned());
        assert_eq!(
            known, other,
            "'{one}' is another element in Rust than before"
        );
        let known = self
            .to_shared
            .entry(other.to_owned())
            .or_insert(one.to_owned());
        assert_eq!(
            known, one,
            "'{other}' in Rust is two elements in TypeScript"
        );
        let (Some(one), Some(other)) = (shared.0.get(one), rust.0.get(other)) else {
            panic!("'{one}' or '{other}' is not there");
        };
        for (ones, others) in ids_in(one).into_iter().zip(ids_in(other)) {
            assert_eq!(
                ones.len(),
                others.len(),
                "other parts in\n{one:#}\nand\n{other:#}"
            );
            for (one, other) in ones.iter().zip(&others) {
                self.pair(one, other, shared, rust);
            }
        }
    }

    pub fn to_rust(&self, id: &str) -> String {
        self.to_rust.get(id).cloned().unwrap_or(id.to_owned())
    }

    /// An update of the Rust screen as it would be with the shared ids.
    pub fn shared(&self, update: &Value) -> Value {
        let name = |id: &Value| {
            let id = id.as_str().unwrap();
            Value::from(self.to_shared.get(id).map_or(id, String::as_str))
        };
        let within = |value: &mut Value| {
            if let Some(id) = value.get_mut("header") {
                *id = name(id);
            }
            for ids in HOLD_IDS {
                for id in value
                    .get_mut(ids)
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    if id.is_string() {
                        *id = name(id);
                    }
                }
            }
        };
        let mut update = update.clone();
        for element in list_of(&mut update, "elements") {
            element["id"] = name(&element["id"]);
            within(element);
            for more in HOLD_MORE {
                if let Some(more) = element.get_mut(more) {
                    within(more);
                }
            }
        }
        for id in list_of(&mut update, "removed") {
            *id = name(id);
        }
        for rows in list_of(&mut update, "rows") {
            rows["table"] = name(&rows["table"]);
        }
        sorted(update)
    }
}

fn list_of<'a>(update: &'a mut Value, name: &str) -> impl Iterator<Item = &'a mut Value> + use<'a> {
    update
        .get_mut(name)
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
}

/// Elements hold each other by their ids, so the order in which an update names them says nothing. A cell that has only a text may be the
/// text itself, and the names of what is remembered have no order.
pub fn sorted(mut update: Value) -> Value {
    for rows in list_of(&mut update, "rows") {
        for cell in list_of(rows, "rows").flat_map(|row| list_of(row, "cells")) {
            if let Some(says) = cell.as_object().filter(|says| says.len() == 1)
                && let Some(text) = says.get("text")
            {
                *cell = text.clone();
            }
        }
    }
    for call in list_of(&mut update, "calls") {
        if let Some(names) = call.get_mut("names").and_then(Value::as_array_mut) {
            names.sort_by_key(Value::to_string);
        }
    }
    let key = |one: &Value| match one {
        Value::Object(one) => {
            let one: &Map<String, Value> = one;
            let of = |name: &str| one.get(name).map(Value::to_string);
            (
                of("id").or(of("table")),
                one.get("from").and_then(Value::as_u64),
            )
        }
        other => (Some(other.to_string()), None),
    };
    for name in ["elements", "removed", "rows"] {
        if let Some(all) = update.get_mut(name).and_then(Value::as_array_mut) {
            all.sort_by_key(key);
        }
    }
    update
}
