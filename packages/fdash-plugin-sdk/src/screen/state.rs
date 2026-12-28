//! A value that the user changes in an element, which the element is bound to.
use std::any::Any;
use std::cell::{Ref, RefCell};
use std::fmt;
use std::rc::Rc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A value that an element changes by itself once it is bound to it: `ui.checkbox("Wrap").bind(&self.wrap)`.
///
/// Only for such values; what no element changes is a plain field. It has no `clone`: a second one would be the same value,
/// which nobody expects of a copy.
#[derive(Default)]
pub struct State<T>(Rc<Held<T>>);

#[derive(Default)]
struct Held<T> {
    value: RefCell<T>,
    /// As long as nobody has changed what fdash kept.
    kept: RefCell<Option<Restored<T>>>,
}

/// A state has the kept value, or its beginning while an element cannot show the kept one, such as a choice that is not there (yet).
struct Restored<T> {
    /// The one of the two that the state does not have now.
    other: Rc<Held<T>>,
    is_hidden: bool,
}

impl<T> State<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(Held {
            value: RefCell::new(value),
            kept: RefCell::default(),
        }))
    }

    /// The screen is drawn after it, as after any change in a handler or in `cx.update`.
    pub fn set(&self, value: T) {
        self.0.value.replace(value);
        self.0.kept.replace(None);
    }

    /// Shows what fdash kept where the element can, and the beginning where it cannot. Whether that is another one than before.
    pub(crate) fn put_right(&self, can_show: impl FnOnce(&T) -> bool) -> bool {
        let mut kept = self.0.kept.borrow_mut();
        let Some(Restored { other, is_hidden }) = kept.as_mut() else {
            return false;
        };
        let value = if *is_hidden {
            &other.value
        } else {
            &self.0.value
        };
        if can_show(&value.borrow()) != *is_hidden {
            return false;
        }
        self.0.value.swap(&other.value);
        *is_hidden = !*is_hidden;
        true
    }

    /// The same value for the listener of an element, which runs after the view is over.
    pub(crate) fn shared(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: Clone> State<T> {
    /// A copy of the value.
    pub fn get(&self) -> T {
        self.0.value.borrow().clone()
    }
}

impl<T: fmt::Debug> fmt::Debug for State<T> {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.value.borrow().fmt(to)
    }
}

/// What fdash has to keep: a kept value that no element could show stays until somebody changes the state.
impl<T: Serialize> Serialize for State<T> {
    fn serialize<To: Serializer>(&self, to: To) -> Result<To::Ok, To::Error> {
        match &*self.0.kept.borrow() {
            Some(kept) if kept.is_hidden => kept.other.value.borrow().serialize(to),
            _ => self.0.value.borrow().serialize(to),
        }
    }
}

impl<'de, T: Deserialize<'de> + 'static> Deserialize<'de> for State<T> {
    fn deserialize<From: Deserializer<'de>>(from: From) -> Result<Self, From::Error> {
        let state = Self::new(T::deserialize(from)?);
        READ.with_borrow_mut(|read| {
            if let Some(read) = read {
                read.push(Rc::clone(&state.0) as Rc<dyn AnyState>);
            }
        });
        Ok(state)
    }
}

thread_local! {
    /// The states that are read now, in their order, for [`states_in`].
    static READ: RefCell<Option<Vec<Rc<dyn AnyState>>>> = const { RefCell::new(None) };
}

/// A state whatever its type.
pub(crate) trait AnyState: Any {
    /// Takes the value of another state as its beginning.
    fn begin_as(&self, beginning: Rc<dyn Any>);
}

impl<T: 'static> AnyState for Held<T> {
    fn begin_as(&self, beginning: Rc<dyn Any>) {
        let other = beginning.downcast().ok();
        self.kept.replace(other.map(|other| Restored {
            other,
            is_hidden: false,
        }));
    }
}

/// What `read` answers, and the states that it has read. The values of a screen have no other way to be found: only the author knows
/// their type.
pub(crate) fn states_in<T>(read: impl FnOnce() -> T) -> (T, Vec<Rc<dyn AnyState>>) {
    READ.set(Some(vec![]));
    let value = read();
    (value, READ.take().unwrap_or_default())
}

impl<T> State<T> {
    /// Only while the view is written: nothing changes it then.
    pub(crate) fn borrow(&self) -> Ref<'_, T> {
        self.0.value.borrow()
    }
}
