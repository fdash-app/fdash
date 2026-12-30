//! The elements of a screen, as an author writes them: `ui.button("Save").on_press(Self::save).primary()`.
//!
//! The order is always the same: the label, the value or what is inside, the handler, options.
mod area;
mod arrange;
mod button;
mod choice;
mod content;
mod controls;
mod ended;
mod field;
mod holds;
mod kinds;
mod menu;
mod new_fields;
mod numbers;
mod parts;
mod text_edit;
mod text_view;
mod words;

pub use arrange::{Barred, Closable, Details, Lined, NewDetails, NewPanel, Placed, Section};
pub(crate) use button::OfRow;
pub use button::{Button, NewButton, NewRowButton, RowButton, RowButtons};
pub use choice::Choice;
pub use content::{
    Banner, Card, Cards, Fact, Image, NewCards, ShownText, ShownTitle, Snippet, Snippets,
};
pub use controls::Controls;
pub use ended::Ended;
pub use field::{Bound, Chosen, Decided, Field, IsBound, NewField, NewValue, Submitted};
pub use menu::{Link, Menu, MenuItems};
pub use new_fields::Splitter;
pub use numbers::Number;
pub(crate) use numbers::Range;
pub(crate) use parts::{Parts, PartsOf, Spot, SpotOf, written};
pub use text_edit::ShownEdit;
pub use text_view::{Given, ShownView};
pub(crate) use words::number;
pub use words::{Collapsed, FieldKind, Icon, ImageSize, Picture, PictureShape, Show, Tone};

use super::drawing::DETAILS;
use super::session::About;

/// Parts below each other. In a column bars, lines and panels at its two ends stay in sight, and what is between them scrolls.
pub struct Area<S>(PartsOf<S>);
/// Parts beside each other. Buttons, fields and bars go into a column of it.
pub struct Row<S>(PartsOf<S>);
/// One low line of small things, 1 unit high.
pub struct Line<S>(PartsOf<S>);
/// One line of things beside each other, 1.5 units high. It only arranges them: `spacer` puts what follows at the other end. Where there is not
/// enough room texts are cut first, then a [`Menu`] in it hides what it may, then fields get narrower. Buttons beside a menu are always seen,
/// so more than one or two belong into it.
pub struct Bar<S>(PartsOf<S>);
/// Buttons at a title, in a banner or in the menu of a table.
pub struct Buttons<S>(PartsOf<S>);

pub(crate) fn buttons_of<S: 'static>(
    spot: &Spot,
    place: &str,
    about: Option<&str>,
    write: impl FnOnce(&mut Buttons<S>),
) -> Vec<String> {
    let parts = spot.parts(place);
    let parts = match about {
        Some(record) => parts.about(record),
        None => parts,
    };
    let mut buttons = Buttons::new(PartsOf::new(parts));
    write(&mut buttons);
    spot.ids_of(buttons.0.into_any())
}

fn record_of(spot: &Spot, about: &About) -> String {
    let to = spot.to.borrow();
    let mut known = to.known.borrow_mut();
    known.names.name_of(about)
}

/// The ids of the parts of details about a record.
fn inside_of<S: 'static, E: Ended>(
    spot: &SpotOf<S>,
    record: &str,
    write: impl FnOnce(&mut Area<S>) -> E,
) -> Vec<String> {
    let mut area = Area(spot.parts(&format!("{DETAILS}{record}")));
    write(&mut area);
    spot.ids_of(area.0)
}

impl<S: 'static> Area<S> {
    pub(crate) fn new(parts: PartsOf<S>) -> Self {
        Self(parts)
    }

    pub(crate) fn parts(self) -> PartsOf<S> {
        self.0
    }
}
