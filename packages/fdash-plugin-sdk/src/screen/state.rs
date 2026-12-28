//! A value that the user changes in an element, which the element is bound to.
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A value that an element changes by itself once it is bound to it: `ui.checkbox("Wrap").bind(&self.wrap)`.
///
/// Only for such values; what no element changes is a plain field. It has no `clone`: a second one would be the same value,
/// which nobody expects of a copy.
#[derive(Default)]
pub struct State<T>(Rc<RefCell<T>>);

impl<T> State<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(RefCell::new(value)))
    }

    /// The screen is drawn after it, as after any change in a handler or in `cx.update`.
    pub fn set(&self, value: T) {
        self.0.replace(value);
    }

    /// The same value for the listener of an element, which runs after the view is over.
    pub(crate) fn shared(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: Clone> State<T> {
    /// A copy of the value.
    pub fn get(&self) -> T {
        self.0.borrow().clone()
    }
}

impl<T: fmt::Debug> fmt::Debug for State<T> {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.borrow().fmt(to)
    }
}

impl<T: Serialize> Serialize for State<T> {
    fn serialize<To: Serializer>(&self, to: To) -> Result<To::Ok, To::Error> {
        self.0.borrow().serialize(to)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for State<T> {
    fn deserialize<From: Deserializer<'de>>(from: From) -> Result<Self, From::Error> {
        T::deserialize(from).map(Self::new)
    }
}

impl<T> State<T> {
    /// Only while the view is written: nothing changes it then.
    pub(crate) fn borrow(&self) -> std::cell::Ref<'_, T> {
        self.0.borrow()
    }
}
