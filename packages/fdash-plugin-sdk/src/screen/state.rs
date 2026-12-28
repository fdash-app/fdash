//! A value that the user changes in an element, which the element is bound to.
use std::any::Any;
use std::cell::{Cell, Ref, RefCell};
use std::fmt;
use std::rc::Rc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::kept_json::{AnyState, Written, beginning_here, is_for_user, written_as};

/// A value that an element changes by itself once it is bound to it: `ui.checkbox("Wrap").bind(&self.wrap)`.
///
/// Only for such values; what no element changes is a plain field. It has no `clone`: a second one would be the same value,
/// which nobody expects of a copy.
pub struct State<T>(Rc<Held<T>>);

struct Held<T> {
    value: RefCell<T>,
    /// As long as nobody has changed what fdash kept.
    kept: RefCell<Option<Restored<T>>>,
    /// It is how the user likes the screen, and not about a file.
    is_of_user: Cell<bool>,
    /// What the state began with, once it was changed. Until then it is its value, or the other one of `kept`.
    beginning: RefCell<Option<T>>,
}

/// A state has the kept value, or its beginning while an element cannot show the kept one, such as a choice that is not there (yet).
struct Restored<T> {
    /// The one of the two that the state does not have now.
    other: Rc<Held<T>>,
    is_hidden: bool,
}

impl<T: 'static> AnyState for Held<T> {
    fn belongs_to_user(&self) {
        self.is_of_user.set(true);
    }

    fn is_of_user(&self) -> bool {
        self.is_of_user.get()
    }

    fn begin_as(&self, beginning: &dyn AnyState) {
        if let Some(beginning) = (beginning as &dyn Any).downcast_ref::<Self>() {
            self.value.swap(&beginning.value);
            self.kept.replace(None);
            // Its value is that now.
            self.beginning.replace(None);
        }
    }
}

impl<T> State<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(Held {
            value: RefCell::new(value),
            kept: RefCell::default(),
            is_of_user: Cell::new(is_for_user()),
            beginning: RefCell::default(),
        }))
    }

    /// The screen is drawn after it, as after any change in a handler or in `cx.update`.
    pub fn set(&self, value: T) {
        if let Some(kept) = self.0.kept.take()
            && !kept.is_hidden
        {
            self.0.value.swap(&kept.other.value);
        }
        let before = self.0.value.replace(value);
        self.0.beginning.borrow_mut().get_or_insert(before);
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

impl<T: Default> Default for State<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: 'static> State<T> {
    pub(crate) fn any(&self) -> Rc<dyn AnyState> {
        Rc::clone(&self.0) as Rc<dyn AnyState>
    }
}

impl<T: Clone> State<T> {
    /// A copy of the value.
    pub fn get(&self) -> T {
        self.0.value.borrow().clone()
    }

    /// What the author gave the state, whatever it has now.
    pub(crate) fn beginning(&self) -> T {
        if let Some(beginning) = &*self.0.beginning.borrow() {
            return beginning.clone();
        }
        match &*self.0.kept.borrow() {
            Some(kept) if !kept.is_hidden => kept.other.value.borrow().clone(),
            _ => self.get(),
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for State<T> {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.value.borrow().fmt(to)
    }
}

/// What [`State::get`] says. For what is kept of a screen see `kept_json.rs`.
impl<T: Serialize + 'static> Serialize for State<T> {
    fn serialize<To: Serializer>(&self, to: To) -> Result<To::Ok, To::Error> {
        match written_as(&self.0) {
            Written::Value => self.0.value.borrow().serialize(to),
            Written::Mark(mark) => mark.serialize(to),
            Written::Kept => match &*self.0.kept.borrow() {
                Some(kept) if kept.is_hidden => kept.other.value.borrow().serialize(to),
                _ => self.0.value.borrow().serialize(to),
            },
        }
    }
}

impl<'de, T: Deserialize<'de> + 'static> Deserialize<'de> for State<T> {
    fn deserialize<From: Deserializer<'de>>(from: From) -> Result<Self, From::Error> {
        // First, before another state is read inside this one.
        let beginning = beginning_here();
        let state = Self::new(T::deserialize(from)?);
        if let Some(other) =
            beginning.and_then(|beginning| (beginning as Rc<dyn Any>).downcast().ok())
        {
            state.0.kept.replace(Some(Restored {
                other,
                is_hidden: false,
            }));
        }
        Ok(state)
    }
}

impl<T> State<T> {
    /// Only while the view is written: nothing changes it then.
    pub(crate) fn borrow(&self) -> Ref<'_, T> {
        self.0.value.borrow()
    }
}
