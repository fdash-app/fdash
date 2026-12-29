//! Actions in one line, which decides by itself which of them are seen.
use std::panic::Location;

use super::parts::{PartsOf, SpotOf};
use super::words::Show;

type Items<'a, S> = Box<dyn FnOnce(&mut MenuItems<S>) + 'a>;

/// Actions in one line, which decides by itself which of them are seen in the room it has. It is made on its own and put into a bar, into the
/// header or anywhere on the screen:
///
/// ```ignore
/// fn tools(&self) -> Menu<'_, Self> {
///     Self::menu(|menu| {
///         menu.button("Find").on_press(Self::find).icon(Icon::Search).show(Show::Always);
///         menu.checkbox("Wrap").bind(&self.wrap).show(Show::Never);
///     })
/// }
/// ```
///
/// An action with an `icon` shows as that alone. [`Show`] says of each whether it is always seen, or never but behind the three dots at the
/// end; the others are seen while there is room, and the last ones go behind the dots first. There a check box has a tick, and a select or
/// a filter is an entry that opens its options.
#[must_use = "a menu shows only where it is put: `bar.menu(self.tools())`"]
pub struct Menu<'a, S> {
    items: Items<'a, S>,
    label: Option<String>,
    /// Where it is made: one that both arrangements of a `by_room` have is the same one.
    at: &'static Location<'static>,
}

/// What is in a [`Menu`].
pub struct MenuItems<S>(pub(super) PartsOf<S>);

impl<'a, S: 'static> Menu<'a, S> {
    #[track_caller]
    pub(crate) fn new(items: impl FnOnce(&mut MenuItems<S>) + 'a) -> Self {
        Self {
            items: Box::new(items),
            label: None,
            at: Location::caller(),
        }
    }

    /// What it is called for those who do not see it; worth it where a screen has several.
    pub fn label(self, label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            ..self
        }
    }

    pub(super) fn put_into(self, parts: &mut PartsOf<S>) {
        let spot = parts.spot(self.at);
        let mut inside = MenuItems(spot.parts(""));
        (self.items)(&mut inside);
        let spot = spot.holding("menu", inside.0);
        if let Some(label) = self.label {
            spot.set("label", label);
        }
    }
}

impl<S: 'static> MenuItems<S> {
    /// A line between two groups, behind the dots.
    #[track_caller]
    pub fn separator(&mut self) {
        let mut spot = self.0.spot(Location::caller());
        spot.add("separator", vec![]);
    }
}

/// A page of the web, while its options are given.
pub struct Link<S>(pub(super) SpotOf<S>);

impl<S: 'static> Link<S> {
    /// Whether it is seen in a [`Menu`].
    pub fn show(self, show: Show) -> Self {
        self.0.set("show", show);
        self
    }

    /// The name of a shortcut, as at a [`Button`](super::Button): its keys open the page.
    pub fn shortcut(self, name: &str) -> Self {
        self.0.set("shortcut", name);
        self
    }
}
