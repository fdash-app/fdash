//! Buttons, by themselves or of a row.
use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::parts::Spot;
use super::words::InBar;
use crate::screen::work::{Handled, Work};

/// A button before it is said what it does.
#[must_use = "a button does nothing without `.on_press(...)`"]
pub struct NewButton<S>(Spot<S>);

/// While its handler works the button is busy, and when it fails the reason stands at it.
pub struct Button<S>(Spot<S>);

impl<S: 'static> NewButton<S> {
    pub(crate) fn new(mut spot: Spot<S>, label: &str) -> Self {
        let state = {
            let to = spot.to.borrow();
            let identity = to.identity("button", label, &spot.id, false);
            let mut known = to.known.borrow_mut();
            known.runs.press_state(&identity, &spot.id, None, None)
        };
        let mut says = json!({ "label": label });
        extend(&mut says, state);
        spot.add("button", says);
        Self(spot)
    }

    pub fn on_press<R: Handled<S>>(self, handler: impl Fn(&mut S) -> R + 'static) -> Button<S> {
        self.0.hear("press", handler);
        Button(self.0)
    }
}

impl<S: 'static> Button<S> {
    fn say(&self, name: &str, value: Value) {
        self.0.set(name, value);
    }

    pub fn in_bar(self, place: InBar) -> Self {
        self.0.set("inBar", place);
        self
    }

    /// The name of a shortcut: its keys do what the element does, from anywhere in the screen, and nothing while it is disabled. One
    /// that the manifest names at the screen, or one of fdash's own: `undo` and `redo`, and `done`, which is Ctrl+Enter.
    pub fn shortcut(self, name: &str) -> Self {
        self.0.set("shortcut", name);
        self
    }
}

pub(crate) fn extend(says: &mut Value, more: Map<String, Value>) {
    if let Some(says) = says.as_object_mut() {
        says.extend(more);
    }
}

macro_rules! button_options {
    ($button:ident) => {
        impl<S: 'static> $button<S> {
            /// What the user most likely wants; Enter in a field beside it and Ctrl+Enter press it.
            pub fn primary(self) -> Self {
                self.say("style", "primary".into());
                self
            }

            /// It cannot be taken back.
            pub fn danger(self) -> Self {
                self.say("style", "danger".into());
                self
            }

            pub fn disabled(self, is_disabled: bool) -> Self {
                self.say("disabled", is_disabled.then_some(true).into());
                self
            }

            /// Asked before the handler runs: "Delete 3 files?"
            pub fn confirm(self, question: impl Into<String>) -> Self {
                self.say("confirm", question.into().into());
                self
            }

            /// What a screen reader says and a tooltip shows, when the label is only a sign such as "↑".
            pub fn name(self, name: impl Into<String>) -> Self {
                self.say("name", name.into().into());
                self
            }
        }
    };
}
button_options!(Button);
button_options!(RowButton);

pub(crate) type RowRun<S> = Rc<dyn Fn(&mut S, String) -> Work<S>>;

/// A button of a row as it was described.
pub(crate) struct OfRow<S> {
    /// Its key, or its label.
    pub name: String,
    pub says: Value,
    pub run: Option<RowRun<S>>,
}

type OfRows<S> = Rc<RefCell<Vec<OfRow<S>>>>;

/// The buttons of one row.
pub struct RowButtons<S> {
    all: OfRows<S>,
    key: Option<String>,
}

impl<S: 'static> RowButtons<S> {
    pub(crate) fn new() -> Self {
        Self {
            all: Rc::default(),
            key: None,
        }
    }

    pub(crate) fn end(self) -> Vec<OfRow<S>> {
        self.all.take()
    }

    /// Names the next button, for one whose label changes.
    #[must_use = "a key belongs to the part that is written with it"]
    pub fn key(&mut self, key: impl ToString) -> &mut Self {
        self.key = Some(key.to_string());
        self
    }

    pub fn button(&mut self, label: impl Into<String>) -> NewRowButton<S> {
        let label = label.into();
        let mut all = self.all.borrow_mut();
        all.push(OfRow {
            name: self.key.take().unwrap_or_else(|| label.clone()),
            says: json!({ "label": label }),
            run: None,
        });
        NewRowButton(RowButton {
            at: all.len() - 1,
            all: Rc::clone(&self.all),
        })
    }
}

/// A button of a row before it is said what it does.
#[must_use = "a button does nothing without `.on_press(...)`"]
pub struct NewRowButton<S>(RowButton<S>);

/// As a [`Button`], but its handler gets the key of the row.
pub struct RowButton<S> {
    all: OfRows<S>,
    at: usize,
}

impl<S: 'static> NewRowButton<S> {
    /// The handler gets the key of the row.
    pub fn on_press<R: Handled<S>>(
        self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> RowButton<S> {
        let run = move |state: &mut S, key| handler(state, key).into_work();
        if let Some(button) = self.0.all.borrow_mut().get_mut(self.0.at) {
            button.run = Some(Rc::new(run));
        }
        self.0
    }
}

impl<S> RowButton<S> {
    fn say(&self, name: &str, value: Value) {
        if let Some(button) = self.all.borrow_mut().get_mut(self.at)
            && let Some(says) = button.says.as_object_mut()
        {
            match value {
                Value::Null => says.remove(name),
                value => says.insert(name.to_owned(), value),
            };
        }
    }
}
