//! The elements of a screen, as an author writes them: `ui.button("Save").on_press(Self::save).primary()`.
//!
//! The order is always the same: the label, the value or what is inside, the handler, options.
mod area;
mod arrange;
mod button;
mod choice;
mod content;
mod controls;
mod field;
mod holds;
mod kinds;
mod new_fields;
mod numbers;
mod parts;
mod words;

pub use arrange::{Barred, Closable, Details, NewDetails, NewPanel, Placed, Section, Split};
pub use button::{Button, NewButton, NewRowButton, RowButton, RowButtons};
pub(crate) use button::{OfRow, extend};
pub use choice::Choice;
pub use content::{Banner, Card, Cards, Fact, Image, NewCards, ShownText, Snippet, Snippets};
pub use controls::Controls;
pub use field::{Bound, Chosen, Decided, Field, NewField, NewValue};
pub use new_fields::Splitter;
pub use numbers::Number;
pub(crate) use numbers::Range;
pub(crate) use parts::{Parts, Spot, written};
pub(crate) use words::number;
pub use words::{Collapsed, FieldKind, ImageSize, InBar, Picture, PictureShape, Tone};

use super::drawing::DETAILS;
use super::session::About;

/// Parts below each other. In a column bars, lines and panels at its two ends stay in sight, and what is between them scrolls.
pub struct Area<S>(Parts<S>);
/// Parts beside each other. Buttons, fields and bars go into a column of it.
pub struct Row<S>(Parts<S>);
/// One low line of small things, 1 unit high.
pub struct Line<S>(Parts<S>);
/// One line of buttons and fields, 1.5 units high. What does not fit goes into a menu "…" where it stood, the last one first. What
/// has `InBar::Always` and the primary button go only when nothing else helps, and a field only gets narrower.
pub struct Bar<S>(Parts<S>);
/// Buttons at a title, in a banner or in the menu of a table.
pub struct Buttons<S>(Parts<S>);

pub(crate) fn buttons_of<S: 'static>(
    spot: &Spot<S>,
    place: &str,
    about: Option<&str>,
    write: impl FnOnce(&mut Buttons<S>),
) -> Vec<String> {
    let parts = spot.parts(place);
    let parts = match about {
        Some(record) => parts.about(record),
        None => parts,
    };
    let mut buttons = Buttons::new(parts);
    write(&mut buttons);
    spot.ids_of(buttons.0)
}

fn record_of<S: 'static>(spot: &Spot<S>, about: &About) -> String {
    let to = spot.to.borrow();
    let mut known = to.known.borrow_mut();
    known.names.name_of(about)
}

/// The ids of the parts of details about a record.
fn inside_of<S: 'static>(
    spot: &Spot<S>,
    record: &str,
    write: impl FnOnce(&mut Area<S>),
) -> Vec<String> {
    let mut area = Area(spot.parts(&format!("{DETAILS}{record}")));
    write(&mut area);
    spot.ids_of(area.0)
}

impl<S: 'static> Area<S> {
    pub(crate) fn new(parts: Parts<S>) -> Self {
        Self(parts)
    }

    pub(crate) fn parts(self) -> Parts<S> {
        self.0
    }
}
