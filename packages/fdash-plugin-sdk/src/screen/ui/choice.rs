//! What a user can choose from.
use serde::Serialize;
use serde_json::{Map, Value};

use super::words::Tone;
use crate::screen::wire::{json_text, object};

/// One of the choices of a filter or a select: `(value, label)` is short for one.
#[derive(Debug, Clone)]
pub struct Choice<T> {
    pub(crate) value: T,
    says: Map<String, Value>,
}

impl<T> Choice<T> {
    pub fn new(value: impl Into<T>, label: impl Into<String>) -> Self {
        let label = Value::from(label.into());
        Self {
            value: value.into(),
            says: object(vec![("label", label)]),
        }
    }

    /// How much there is of it, which a filter shows.
    pub fn count(self, count: usize) -> Self {
        self.with("count", count.into())
    }

    /// What the count means; for a filter.
    pub fn tone(self, tone: Tone) -> Self {
        self.with("tone", tone.into())
    }

    fn with(mut self, name: &str, value: Value) -> Self {
        self.says.insert(name.to_owned(), value);
        self
    }
}

impl<T, V: Into<T>, L: Into<String>> From<(V, L)> for Choice<T> {
    fn from((value, label): (V, L)) -> Self {
        Self::new(value, label)
    }
}

impl<T: Serialize> Choice<T> {
    pub(crate) fn tell(&self) -> Value {
        let mut says = self.says.clone();
        says.insert("key".to_owned(), key_of(&self.value).into());
        says.into()
    }
}

/// A value on the wire: as JSON, a text and the name of an enum without quotes.
pub(crate) fn key_of(value: &impl Serialize) -> String {
    serde_json::to_value(value).map_or_else(|_| String::new(), text_of)
}

fn text_of(value: Value) -> String {
    match value {
        Value::String(text) => text,
        Value::Null => String::new(),
        other => json_text(&other),
    }
}
