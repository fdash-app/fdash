//! What is written in an element or a cell, as the user reads it.
use serde_json::Value;

use crate::screen::drawing::text;

const TEXTS: [&str; 9] = [
    "label", "title", "subtitle", "name", "text", "value", "was", "info", "error",
];
const HOLD_TEXTS: [&str; 6] = ["columns", "options", "items", "facts", "details", "empty"];

pub(super) fn texts_of(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(all) => all.iter().flat_map(texts_of).collect(),
        Value::Object(_) => {
            let own = TEXTS.iter().map(|name| text(value, name).to_owned());
            let inside = HOLD_TEXTS.iter().filter_map(|name| value.get(name));
            let all = own.chain(inside.flat_map(texts_of));
            all.filter(|text| !text.is_empty()).collect()
        }
        _ => vec![],
    }
}

/// What the user calls an element.
pub(super) fn name_of(element: &Value) -> &str {
    let named = ["label", "title", "text"].into_iter();
    let mut named = named.filter(|name| element.get(name).is_some());
    named.next().map_or("", |name| text(element, name))
}

pub(super) fn listed<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let names: Vec<_> = names.into_iter().map(|name| format!("'{name}'")).collect();
    match names.is_empty() {
        true => "nothing of the kind".to_owned(),
        false => names.join(", "),
    }
}
