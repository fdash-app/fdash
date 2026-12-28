//! States in the JSON of what fdash keeps of a screen: how each finds its beginning, whatever stands around it.
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::placed::Placed;
use super::wire::object;

/// Where a state stood in the beginning. No field and no variant of an author has such a name.
const MARK: &str = "\0state";

/// A state whatever its type.
pub(crate) trait AnyState: Any {
    /// Takes the value of a state of the same type, and nothing kept is behind it any more.
    fn begin_as(&self, beginning: &dyn AnyState);
}

type States = Vec<Rc<dyn AnyState>>;

/// What the states write and read now. Only the author knows their type and where they are, so the way there is through serde.
enum Now {
    /// Something of the author, such as a value for `kv`.
    Usual,
    /// What fdash has to keep.
    Keeping,
    /// Where they are.
    Marking(States),
    /// What was kept. `here`: the beginning of what stands in the place that is read now.
    Reading { states: States, here: Option<usize> },
}

thread_local! {
    static NOW: RefCell<Now> = const { RefCell::new(Now::Usual) };
}

/// What a state writes.
pub(crate) enum Written {
    /// What the state has.
    Value,
    /// Also when no element could show it.
    Kept,
    Mark(Map<String, Value>),
}

pub(crate) fn written_as<T: AnyState>(state: &Rc<T>) -> Written {
    NOW.with_borrow_mut(|now| match now {
        Now::Usual | Now::Reading { .. } => Written::Value,
        Now::Keeping => Written::Kept,
        Now::Marking(states) => {
            states.push(Rc::clone(state) as Rc<dyn AnyState>);
            Written::Mark(object(vec![(MARK, (states.len() - 1).into())]))
        }
    })
}

/// The state that stood in the beginning where one is read now.
pub(crate) fn beginning_here() -> Option<Rc<dyn AnyState>> {
    NOW.with_borrow_mut(|now| match now {
        Now::Reading { states, here } => states.get(here.take()?).cloned(),
        _ => None,
    })
}

/// Reads what stands in a place with these marks.
pub(super) fn read_at<T>(marks: Option<&Value>, read: impl FnOnce() -> T) -> T {
    let mark = marks.and_then(|marks| marks.get(MARK)?.as_u64());
    let set = |to: Option<usize>| {
        NOW.with_borrow_mut(|now| {
            if let Now::Reading { here, .. } = now {
                *here = to;
            }
        });
    };
    set(mark.and_then(|mark| usize::try_from(mark).ok()));
    let value = read();
    // Something else than a state may stand there now.
    set(None);
    value
}

/// Writes what fdash has to keep: a kept value that no element could show stays until somebody changes the state.
pub(crate) fn keeping<T>(write: impl FnOnce() -> T) -> T {
    NOW.set(Now::Keeping);
    let written = write();
    NOW.set(Now::Usual);
    written
}

/// Which state stands in a place with these marks.
fn place_of(marks: &Value) -> Option<usize> {
    let fields = marks.as_object().filter(|fields| fields.len() == 1)?;
    usize::try_from(fields.get(MARK)?.as_u64()?).ok()
}

/// `states`: how many there are.
fn plain(marks: &Value, states: usize) -> Option<String> {
    if place_of(marks).is_some_and(|place| place < states) {
        return None;
    }
    let Some(fields) = marks.as_object().filter(|fields| !fields.is_empty()) else {
        return Some(String::new());
    };
    fields.iter().find_map(|(name, marks)| {
        let inside = plain(marks, states)?;
        Some(match inside.as_str() {
            "" => name.clone(),
            inside => format!("{name}.{inside}"),
        })
    })
}

/// The states of a beginning, and where they are.
pub(crate) struct Beginnings {
    states: States,
    /// The beginning as JSON with a mark in the place of each state.
    marks: Value,
}

impl Beginnings {
    /// `write` writes the beginning.
    pub fn new<E>(write: impl FnOnce() -> Result<Value, E>) -> Result<Self, E> {
        NOW.set(Now::Marking(vec![]));
        let marks = write();
        let states = match NOW.replace(Now::Usual) {
            Now::Marking(states) => states,
            _ => vec![],
        };
        let marks = marks?;
        Ok(Self { states, marks })
    }

    /// The place of the first thing in it that is no state, such as `look.size`.
    pub fn plain(&self) -> Option<String> {
        plain(&self.marks, self.states.len())
    }

    /// Each state takes the value of the one that stands in the same place in `other`.
    pub fn begin_as(&self, other: &Self) {
        self.pair(&self.marks, other, &other.marks);
    }

    fn pair(&self, marks: &Value, other: &Self, others: &Value) {
        let state = |of: &Self, marks: &Value| of.states.get(place_of(marks)?).cloned();
        if let (Some(state), Some(beginning)) = (state(self, marks), state(other, others)) {
            state.begin_as(&*beginning);
            return;
        }
        for (name, marks) in marks.as_object().into_iter().flatten() {
            if let Some(others) = others.get(name) {
                self.pair(marks, other, others);
            }
        }
    }

    /// Reads `value`; the states in it know their beginnings then. `kept`: the fields that fdash has, or nothing when all of it is what
    /// fdash has.
    pub fn read<T: DeserializeOwned>(
        &self,
        value: Value,
        kept: Option<&[&String]>,
    ) -> serde_json::Result<T> {
        let marks = match kept {
            None => self.marks.clone(),
            Some(names) => {
                let mut marks = Map::new();
                for name in names {
                    if let Some(one) = self.marks.get(name) {
                        marks.insert((*name).clone(), one.clone());
                    }
                }
                marks.into()
            }
        };
        let states = self.states.clone();
        NOW.set(Now::Reading { states, here: None });
        let read = read_at(Some(&marks), || {
            T::deserialize(Placed::new(value, Some(&marks)))
        });
        NOW.set(Now::Usual);
        read
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    use super::*;
    use crate::screen::State;

    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    enum Shown {
        State(u64),
        Width(State<f64>),
    }

    #[derive(Serialize, Deserialize)]
    struct Look {
        shown: Shown,
        width: State<f64>,
    }

    #[test]
    fn a_variant_named_state_is_no_mark() {
        let (shown, width) = (Shown::State(0), State::new(25.0));
        let look = Look { shown, width };
        let beginnings = Beginnings::new(|| serde_json::to_value(look)).unwrap();
        let kept = json!({ "shown": { "width": 200 }, "width": 200 });
        let look: Look = beginnings.read(kept, None).unwrap();
        // The beginning of `width` is not that of the state in the enum, which has none.
        assert!(look.width.put_right(|_| false));
        let Shown::Width(shown) = look.shown else {
            panic!("another variant");
        };
        assert!(!shown.put_right(|_| false));
    }
}
