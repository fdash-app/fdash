//! The text of a view on the screen, while its options are given.
use serde_json::{Map, Value};

use super::parts::{Spot, SpotOf};
use crate::screen::limits::{BROKEN_LINE_LEAST, BROKEN_LINE_MOST};
use crate::screen::state::State;
use crate::screen::text_view::{KeyAct, TextView};
use crate::text::ReadAs;

/// What an option of a text takes: a value, or the [`State`] that has it, which the element only reads. `None` is as without the option.
pub trait Given<T>: sealed::Sealed {
    #[doc(hidden)]
    fn read(self) -> Option<T>;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for bool {}
    impl Sealed for u64 {}
    impl Sealed for super::ReadAs {}
    impl Sealed for &str {}
    impl Sealed for String {}
    impl<T> Sealed for &super::State<T> {}
    impl<G: Sealed> Sealed for Option<G> {}
}

impl Given<Self> for bool {
    fn read(self) -> Option<Self> {
        Some(self)
    }
}

impl Given<Self> for u64 {
    fn read(self) -> Option<Self> {
        Some(self)
    }
}

impl Given<Self> for ReadAs {
    fn read(self) -> Option<Self> {
        Some(self)
    }
}

impl Given<String> for &str {
    fn read(self) -> Option<String> {
        Some(self.to_owned())
    }
}

impl Given<Self> for String {
    fn read(self) -> Option<Self> {
        Some(self)
    }
}

impl<T: Clone> Given<T> for &State<T> {
    fn read(self) -> Option<T> {
        Some(self.get())
    }
}

impl<T, G: Given<T>> Given<T> for Option<G> {
    fn read(self) -> Option<T> {
        self?.read()
    }
}

/// The text of a view, to scroll, select and copy in, while its options are given. It fills the room there is, as a table does.
pub struct ShownView<S> {
    spot: SpotOf<S>,
    search: Search,
}

/// What is looked for in a text, while it is said.
#[derive(Default)]
pub(super) struct Search(Map<String, Value>);

impl Search {
    pub fn text(&mut self, text: impl Given<String>) {
        match text.read() {
            Some(text) => drop(self.0.insert("text".to_owned(), text.into())),
            None => drop(self.0.remove("text")),
        }
    }

    pub fn match_case(&mut self, is_on: impl Given<bool>) {
        match is_on.read() {
            Some(true) => drop(self.0.insert("matchCase".to_owned(), true.into())),
            _ => drop(self.0.remove("matchCase")),
        }
    }

    pub fn replacement(&mut self, text: impl Given<String>) {
        match text.read() {
            Some(text) => drop(self.0.insert("replacement".to_owned(), text.into())),
            None => drop(self.0.remove("replacement")),
        }
    }

    /// Nothing without a text.
    pub fn tell(&self) -> Value {
        match self.0.contains_key("text") {
            true => self.0.clone().into(),
            false => Value::Null,
        }
    }
}

impl Spot {
    /// What fdash does itself with a view, wherever that stands.
    pub(super) fn act(&self, act: &KeyAct) {
        let number = |view: &TextView| self.to.borrow().known.borrow_mut().views.of(view);
        self.set("act", act.tell(number));
    }
}

/// Its number, which says where the user is in it. The view may stand anywhere on the screen.
pub(super) fn text_place<S: 'static>(mut spot: SpotOf<S>, view: &TextView) {
    if let Err(why) = view.is_kept() {
        spot.fail(why);
    }
    let number = spot.to.borrow().known.borrow_mut().views.of(view);
    spot.add("textPlace", vec![("view", number.into())]);
}

impl<S: 'static> ShownView<S> {
    pub(crate) fn new(mut spot: SpotOf<S>, label: &str, view: &TextView) -> Self {
        let number = spot.to.borrow_mut().show_view(view, &spot.id);
        let source = view.source().unwrap_or_else(|why| {
            spot.fail(why);
            Value::Null
        });
        let says = vec![
            ("label", label.into()),
            ("view", number.into()),
            ("source", source),
        ];
        spot.add("textView", says);
        let search = Search::default();
        Self { spot, search }
    }

    fn flag(self, name: &str, is_on: impl Given<bool>) -> Self {
        self.spot.flag(name, is_on.read() == Some(true));
        self
    }

    /// Breaks long lines; else they are scrolled.
    pub fn wrap(self, is_on: impl Given<bool>) -> Self {
        self.flag("wrap", is_on)
    }

    pub fn line_numbers(self, are_on: impl Given<bool>) -> Self {
        self.flag("lineNumbers", are_on)
    }

    /// Breaks a line of more bytes there, also without [`wrap`](Self::wrap): from 1,024 to 16,384, and 2,048 without this. With more, very
    /// long lines scroll slower.
    pub fn break_lines_after(self, bytes: impl Given<u64>) -> Self {
        let bytes = bytes.read();
        if let Some(bytes) = bytes
            && !(BROKEN_LINE_LEAST..=BROKEN_LINE_MOST).contains(&bytes)
        {
            self.spot.fail(format!(
                "`break_lines_after` is {bytes}, and it has to be from {BROKEN_LINE_LEAST} to {BROKEN_LINE_MOST}"
            ));
        }
        self.spot
            .set("breakLinesAfter", bytes.map_or(Value::Null, Value::from));
        self
    }

    /// What the user chose in a `select` of [`encodings`](crate::encodings). Give it for a file, so that another encoding can be chosen when
    /// fdash guessed wrong; [`is_encoding_guessed`](crate::Text::is_encoding_guessed) says when it may have. Without it fdash itself offers the
    /// choice above the text while the encoding is in doubt.
    pub fn encoding(self, chosen: impl Given<ReadAs>) -> Self {
        let chosen = chosen.read().map(ReadAs::name);
        self.spot
            .set("encoding", chosen.map_or(Value::Null, Value::from));
        self
    }

    /// Begins at the end, and stays there while the file grows, unless the user scrolls up.
    pub fn follow(self, is_on: impl Given<bool>) -> Self {
        self.flag("follow", is_on)
    }

    /// What is looked for. When it changes in a small text ([`is_small`](crate::Text::is_small)), the view goes to the next match by itself;
    /// a large one waits for [`find_next`](TextView::find_next). Nothing is found for an empty text; with `None` the search is over, and the
    /// last match is selected: `.search(self.is_searching.then_some(&self.find))`.
    pub fn search(mut self, text: impl Given<String>) -> Self {
        self.search.text(text);
        self.tell_search()
    }

    /// Upper and lower case count in the search.
    pub fn match_case(mut self, is_on: impl Given<bool>) -> Self {
        self.search.match_case(is_on);
        self.tell_search()
    }

    fn tell_search(self) -> Self {
        self.spot.set("search", self.search.tell());
        self
    }
}
