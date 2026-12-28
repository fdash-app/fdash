//! Buttons, by themselves or of a row.
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use serde_json::{Map, Value};

use super::parts::SpotOf;
use super::words::{Icon, Show};
use crate::screen::erased::{Of, hears};
use crate::screen::text_view::KeyAct;
use crate::screen::wire::object;
use crate::screen::work::{Handled, Hears};

/// A button before it is said what it does.
#[must_use = "a button does nothing without `.on_press(...)` or `.does(...)`"]
pub struct NewButton<S>(SpotOf<S>);

/// While its handler works the button is busy, and when it fails the reason stands at it.
pub struct Button<S>(SpotOf<S>);

impl<S: 'static> NewButton<S> {
    pub(crate) fn new(mut spot: SpotOf<S>, label: &str) -> Self {
        let mut says = spot.press_state(label);
        says.insert("label".to_owned(), label.into());
        spot.add_object("button", says);
        Self(spot)
    }

    pub fn on_press<R: Handled<S>>(self, handler: impl Fn(&mut S) -> R + 'static) -> Button<S> {
        self.0.hear("press", handler);
        Button(self.0)
    }

    /// In place of a handler: fdash does it itself, also while the plugin is busy, once the plugin has answered what the user did before.
    pub fn does(self, act: KeyAct) -> HeldButton<S> {
        self.0.act(&act);
        HeldButton(Button(self.0))
    }
}

impl<S: 'static> Button<S> {
    fn say(&self, name: &str, value: Value) {
        self.0.set(name, value);
    }

    /// While its shortcut is held it is pressed again and again, each time once the time before is done. Not for a button that asks
    /// or whose work cannot be taken back.
    pub fn repeats(self) -> HeldButton<S> {
        self.0.set("repeats", true);
        HeldButton(self)
    }

    /// Whether it is seen in a [`Menu`](super::Menu).
    pub fn show(self, show: Show) -> Self {
        self.0.set("show", show);
        self
    }

    /// Stands before the label, and in place of it in a [`Menu`](super::Menu), where the label is the tooltip.
    pub fn icon(self, icon: Icon) -> Self {
        self.0.set("icon", icon);
        self
    }

    /// For a button that opens something on the screen and closes it when it is pressed again, such as a panel: whether that is open. The
    /// button shows it, and a screen reader says it. While it is `true`, the keys of its shortcut go to another element that has the same
    /// one, if there is one: give it to the field in the panel, and they lead back there instead of closing it.
    pub fn open(self, is_open: bool) -> Self {
        self.0.set("open", is_open);
        self
    }

    /// The name of a shortcut: its keys do what the element does, from anywhere in the screen, and nothing while it is disabled. One
    /// that the manifest names at the screen, or one of fdash's own: `undo` and `redo`, and `done`, which is Ctrl+Enter.
    pub fn shortcut(self, name: &str) -> Self {
        self.0.set("shortcut", name);
        self
    }
}

/// A [`Button`] that does no harm when it is pressed again, after `.repeats()` or `.does(...)`. It has no `confirm` and no `danger`.
pub struct HeldButton<S>(Button<S>);

impl<S: 'static> HeldButton<S> {
    /// As [`Button::repeats`].
    pub fn repeats(self) -> Self {
        self.0.0.set("repeats", true);
        self
    }

    /// As [`Button::shortcut`].
    pub fn shortcut(self, name: &str) -> Self {
        Self(self.0.shortcut(name))
    }

    /// Whether it is seen in a [`Menu`](super::Menu).
    pub fn show(self, show: Show) -> Self {
        Self(self.0.show(show))
    }

    /// As [`Button::icon`].
    pub fn icon(self, icon: Icon) -> Self {
        Self(self.0.icon(icon))
    }

    /// As [`Button::primary`].
    pub fn primary(self) -> Self {
        Self(self.0.primary())
    }

    pub fn disabled(self, is_disabled: bool) -> Self {
        Self(self.0.disabled(is_disabled))
    }

    /// As [`Button::name`].
    pub fn name(self, name: impl Into<String>) -> Self {
        Self(self.0.name(name))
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

/// A button of a row as it was described.
pub(crate) struct OfRow {
    /// Its key, or its label.
    pub name: String,
    pub says: Map<String, Value>,
    pub run: Option<Hears<String>>,
}

type OfRows = Rc<RefCell<Vec<OfRow>>>;

/// The buttons of one row.
pub struct RowButtons<S> {
    all: OfRows,
    key: Option<String>,
    of: Of<S>,
}

impl<S: 'static> RowButtons<S> {
    pub(crate) fn new() -> Self {
        Self {
            all: Rc::default(),
            key: None,
            of: PhantomData,
        }
    }

    pub(crate) fn end(self) -> Vec<OfRow> {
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
            says: object(vec![("label", label.into())]),
            run: None,
        });
        NewRowButton(RowButton {
            at: all.len() - 1,
            all: Rc::clone(&self.all),
            of: PhantomData,
        })
    }
}

/// A button of a row before it is said what it does.
#[must_use = "a button does nothing without `.on_press(...)`"]
pub struct NewRowButton<S>(RowButton<S>);

/// As a [`Button`], but its handler gets the key of the row.
pub struct RowButton<S> {
    all: OfRows,
    at: usize,
    of: Of<S>,
}

impl<S: 'static> NewRowButton<S> {
    /// The handler gets the key of the row.
    pub fn on_press<R: Handled<S>>(
        self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> RowButton<S> {
        if let Some(button) = self.0.all.borrow_mut().get_mut(self.0.at) {
            button.run = Some(hears(handler));
        }
        self.0
    }
}

impl<S> RowButton<S> {
    fn say(&self, name: &str, value: Value) {
        if let Some(button) = self.all.borrow_mut().get_mut(self.at) {
            match value {
                Value::Null => button.says.remove(name),
                value => button.says.insert(name.to_owned(), value),
            };
        }
    }
}
