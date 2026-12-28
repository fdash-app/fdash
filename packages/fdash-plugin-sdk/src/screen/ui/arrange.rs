//! How parts stand beside and below each other, and what lies over them.
use serde_json::{Value, json};

use super::parts::Spot;
use super::words::{Collapsed, number};
use super::{Buttons, buttons_of};
use crate::screen::work::Handled;

/// A row or a column while it is said how much room it takes.
pub struct Placed<S>(pub(crate) Spot<S>);

/// A bar, while its options are given.
pub struct Barred<S>(pub(crate) Spot<S>);

impl<S: 'static> Barred<S> {
    /// What it is called for those who do not see it, such as "Tools for the shelves"; worth it where a screen has several.
    pub fn label(self, label: impl Into<String>) -> Self {
        self.0.set("label", label.into());
        self
    }
}

/// Details that have all they need, while their options are given.
pub struct Details<S> {
    spot: Spot<S>,
    record: String,
}

fn units<S: 'static>(spot: &Spot<S>, name: &str, wire: &str, units: f64) {
    if !(1.0..=200.0).contains(&units) || (units * 2.0).fract() != 0.0 {
        let why = "and it has to be from 1 to 200, in halves";
        spot.fail(format!("`{name}` is {units}, {why}"));
    }
    spot.set(wire, number(units));
}

macro_rules! takes_room {
    ($part:ident, $self:ident => $spot:expr) => {
        impl<S: 'static> $part<S> {
            /// So many shares of the room that the others leave: 2 beside 1 is two thirds, and 1 is what a part has without it. In a column it
            /// makes the part take the height that is left and scroll by itself.
            pub fn shares($self, shares: impl Into<f64>) -> Self {
                let shares = shares.into();
                if !(0.01..=1000.0).contains(&shares) {
                    let why = "and it has to be from 0.01 to 1000";
                    $spot.fail(format!("`shares` is {shares}, {why}"));
                }
                $spot.set("shares", number(shares));
                $self
            }

            /// So many units instead of a share. A unit is a line of the app's text with its room, the same in both directions; they go in
            /// halves. Down it is the least: a part grows with what is in it.
            pub fn units($self, count: impl Into<f64>) -> Self {
                units(&$spot, "units", "units", count.into());
                $self
            }

            /// The least it can be used with, in units: 12 across and 6 down without. Parts of a row that do not fit beside each other stand
            /// below each other, and a border is not moved further.
            pub fn at_least($self, count: impl Into<f64>) -> Self {
                units(&$spot, "at_least", "atLeast", count.into());
                $self
            }

            /// It is left out where the row has not enough room for all.
            pub fn hides($self) -> Self {
                $spot.set("littleRoom", "hide");
                $self
            }
        }
    };
}
takes_room!(Placed, self => self.0);
takes_room!(Details, self => self.spot);

/// What the user can close, before it is said what happens then.
pub struct Closable<S> {
    pub(crate) spot: Spot<S>,
}

impl<S: 'static> Closable<S> {
    /// Written already, but for what closes it. While the handler works it counts as closed.
    pub(crate) fn new(mut spot: Spot<S>, kind: &str, says: Value) -> Self {
        let is_busy = {
            let to = spot.to.borrow();
            let known = to.known.borrow();
            known.closing.contains(&spot.id)
        };
        spot.add(kind, says);
        spot.flag("busy", is_busy && kind != "details");
        Self { spot }
    }
}

/// A dialog or a panel before it is said what happens when the user closes it.
#[must_use = "the user cannot close it without `.on_close(...)`"]
pub struct NewPanel<S>(pub(crate) Closable<S>);

impl<S: 'static> NewPanel<S> {
    /// It shows as long as the view writes it, so the handler has to change what the view looks at.
    pub fn on_close<R: Handled<S>>(self, handler: impl Fn(&mut S) -> R + 'static) {
        self.0.spot.hear("dismiss", handler);
    }
}

/// Details before it is said what happens when the user goes back to the rest of the screen.
#[must_use = "the user finds no way back without `.on_close(...)`"]
pub struct NewDetails<S> {
    pub(crate) closable: Closable<S>,
    pub(crate) record: String,
}

impl<S: 'static> NewDetails<S> {
    pub fn on_close<R: Handled<S>>(self, handler: impl Fn(&mut S) -> R + 'static) -> Details<S> {
        let spot = self.closable.spot;
        spot.hear("dismiss", handler);
        Details {
            spot,
            record: self.record,
        }
    }
}

impl<S: 'static> Details<S> {
    /// Where there is no room beside the others, the details cover the screen. `false` leaves them out there, so a screen that shows the
    /// details of the row under the cursor gives `true` only when the user opens a row. `true` without it.
    pub fn open(self, is_open: bool) -> Self {
        self.spot.flag("open", is_open);
        self
    }

    /// Small buttons at the title, such as "Previous" and "Next". They keep the focus when the details become others.
    pub fn actions(self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        let ids = buttons_of(&self.spot, ".actions", Some(&self.record), buttons);
        self.spot.set("actions", ids);
        self
    }
}

/// Parts below a title, while its options are given.
pub struct Section<S>(pub(crate) Spot<S>);

impl<S: 'static> Section<S> {
    /// Buttons at the title.
    pub fn actions(self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        let ids = buttons_of(&self.0, ".actions", None, buttons);
        self.0.set("actions", ids);
        self
    }

    /// The user can fold it, and it begins like this.
    pub fn collapsed(self, begins: Collapsed) -> Self {
        self.0.set("collapsed", begins);
        self
    }
}

/// A list and the details of what was chosen in it: a row with details does the same, and more.
#[doc(hidden)]
pub struct Split<S>(pub(crate) Spot<S>);

impl<S: 'static> Split<S> {
    pub fn empty(self, text: impl Into<String>) -> Self {
        self.0.set("empty", text.into());
        self
    }

    pub fn details<R: Handled<S>>(
        self,
        title: impl Into<String>,
        about: impl Into<super::About>,
        is_open: bool,
        parts: impl FnOnce(&mut super::Area<S>),
        on_close: impl Fn(&mut S) -> R + 'static,
    ) -> Self {
        let record = super::record_of(&self.0, &about.into());
        let children = super::inside_of(&self.0, &record, parts);
        let mut details = json!({ "record": record, "title": title.into(), "children": children });
        if let Some(details) = details.as_object_mut().filter(|_| is_open) {
            details.insert("open".to_owned(), true.into());
        }
        self.0.set("details", details);
        self.0.hear("dismiss", on_close);
        self
    }
}
