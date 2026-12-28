//! How a screen makes objects of the wire.
use serde_json::{Map, Value};

/// What a property says; without a value it is left out, as the wire has none for that. One function for all objects, so that each
/// costs only its names.
pub(crate) fn object(says: Vec<(&str, Value)>) -> Map<String, Value> {
    let mut object = Map::new();
    for (name, value) in says {
        if !value.is_null() {
            object.insert(name.to_owned(), value);
        }
    }
    object
}

/// The value of a property that is only there when it is `true`.
pub(crate) fn flag(is_on: bool) -> Value {
    match is_on {
        true => Value::Bool(true),
        false => Value::Null,
    }
}

/// Another object laid over one.
pub(crate) fn extend(says: &mut Map<String, Value>, more: Map<String, Value>) {
    for (name, value) in more {
        says.insert(name, value);
    }
}

/// Not through `to_string` of a value: that has the whole writer of indented JSON with it.
pub(crate) fn json_text(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}
