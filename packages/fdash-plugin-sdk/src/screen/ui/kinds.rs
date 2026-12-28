//! The kinds of fields: what each holds and how it stands on the wire.
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;

use serde::Serialize;
use serde_json::{Map, Value};

use super::choice::{Choice, key_of};
use super::numbers::{Number, Range};
use super::parts::Spot;
use crate::screen::drawing::text;
use crate::screen::error::Result;
use crate::screen::wire::{json_text, object};

mod sealed {
    pub trait Sealed {}
}

/// A kind of field.
pub trait Kind: sealed::Sealed + 'static {
    /// What the user changes.
    type Value: 'static;
    /// Whether an element can show it. A value that fdash kept may not fit any more.
    #[doc(hidden)]
    fn can_show(&self, _value: &Self::Value) -> bool {
        true
    }
    #[doc(hidden)]
    fn tell(&self, value: &Self::Value) -> Value;
    /// `None`: that is no value of this field, so it is passed over.
    #[doc(hidden)]
    fn read(&self, message: &Value) -> Result<Option<Self::Value>>;
}

/// The kind of [`text_field`](super::Area::text_field).
#[derive(Clone)]
pub struct Text(pub(crate) ());
/// The kind of [`checkbox`](super::Area::checkbox).
#[derive(Clone)]
pub struct Check(pub(crate) ());
/// The kind of [`number_field`](super::Area::number_field).
#[derive(Clone)]
pub struct Digits<N> {
    pub(crate) range: Rc<Cell<Range>>,
    number: PhantomData<N>,
}
/// The kind of [`select`](super::Area::select).
#[derive(Clone)]
pub struct Pick<T>(pub(crate) Rc<[Choice<T>]>);
/// The kind of [`filter`](super::Area::filter).
#[derive(Clone)]
pub struct Sift<T>(pub(crate) Rc<[Choice<T>]>);
/// The kind of [`splitter`](super::Area::splitter).
#[derive(Clone)]
pub struct Border(pub(crate) ());

impl sealed::Sealed for Text {}
impl sealed::Sealed for Check {}
impl<N> sealed::Sealed for Digits<N> {}
impl<T> sealed::Sealed for Pick<T> {}
impl<T> sealed::Sealed for Sift<T> {}
impl sealed::Sealed for Border {}

impl Kind for Text {
    type Value = String;

    fn tell(&self, value: &String) -> Value {
        value.as_str().into()
    }

    fn read(&self, message: &Value) -> Result<Option<String>> {
        Ok(Some(text(message, "value").to_owned()))
    }
}

impl Kind for Check {
    type Value = bool;

    fn tell(&self, value: &bool) -> Value {
        (*value).into()
    }

    fn read(&self, message: &Value) -> Result<Option<bool>> {
        Ok(Some(message.get("value") == Some(&Value::Bool(true))))
    }
}

impl<N: Number> Digits<N> {
    pub(crate) fn new() -> Self {
        Self {
            range: Rc::new(Cell::new(Range::of::<N>())),
            number: PhantomData,
        }
    }
}

impl<N: Number> Kind for Digits<N> {
    type Value = N;

    fn tell(&self, value: &N) -> Value {
        value.shown().into()
    }

    fn read(&self, message: &Value) -> Result<Option<N>> {
        self.range.get().read(text(message, "value")).map(Some)
    }
}

/// Nothing chosen is shown, too.
fn is_among<T: Serialize>(choices: &[Choice<T>], value: &T) -> bool {
    let key = key_of(value);
    key.is_empty() || choices.iter().any(|one| key_of(&one.value) == key)
}

fn chosen<T: Clone + Serialize>(choices: &[Choice<T>], message: &Value) -> Option<T> {
    let key = text(message, "value");
    let one = choices.iter().find(|one| key_of(&one.value) == key);
    one.map(|one| one.value.clone())
}

impl<T: Clone + Serialize + 'static> Kind for Pick<T> {
    type Value = T;

    fn can_show(&self, value: &T) -> bool {
        is_among(&self.0, value)
    }

    fn tell(&self, value: &T) -> Value {
        key_of(value).into()
    }

    fn read(&self, message: &Value) -> Result<Option<T>> {
        Ok(chosen(&self.0, message))
    }
}

impl<T: Clone + Serialize + 'static> Kind for Sift<T> {
    type Value = T;

    fn can_show(&self, value: &T) -> bool {
        is_among(&self.0, value)
    }

    fn tell(&self, value: &T) -> Value {
        key_of(value).into()
    }

    fn read(&self, message: &Value) -> Result<Option<T>> {
        Ok(chosen(&self.0, message))
    }
}

impl Kind for Border {
    type Value = f64;

    fn can_show(&self, value: &f64) -> bool {
        (1.0..=99.0).contains(value)
    }

    fn tell(&self, value: &f64) -> Value {
        super::words::number(*value)
    }

    fn read(&self, message: &Value) -> Result<Option<f64>> {
        Ok(message.get("value").and_then(Value::as_f64))
    }
}

/// What a kind of field says beside its value.
pub(crate) fn says_of<T: Serialize>(choices: &[Choice<T>]) -> Map<String, Value> {
    let options: Vec<_> = choices.iter().map(Choice::tell).collect();
    object(vec![("options", options.into())])
}

/// Why the text typed last did not count, as it stands at the field with this value.
pub(crate) fn refusal(spot: &Spot, label: &str, value: &Value) -> Option<String> {
    let value = match value {
        Value::String(text) => text.clone(),
        other => json_text(other),
    };
    let to = spot.to.borrow();
    let identity = to.identity("field", label, &spot.id, false);
    let mut known = to.known.borrow_mut();
    let runs = &mut known.runs;
    runs.refusal(&identity, &value, &spot.id, None, None)
}
