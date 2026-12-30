//! The text to edit on the screen, while its options are given.
use serde_json::Value;

use super::parts::SpotOf;
use super::text_view::{Given, Search};
use crate::screen::text_view::TextView;
use crate::text::ReadAs;

/// The text of a file to edit, while its options are given. It fills the room there is, as a table does.
pub struct ShownEdit<S> {
    spot: SpotOf<S>,
    /// The encoding that the plugin opened the text in.
    own: Value,
    search: Search,
}

impl<S: 'static> ShownEdit<S> {
    pub(crate) fn new(mut spot: SpotOf<S>, label: &str, view: &TextView) -> Self {
        let number = spot.to.borrow_mut().show_view(view, &spot.id);
        let source = view.source().unwrap_or_else(|why| {
            spot.fail(why);
            Value::Null
        });
        let of_file = |name: &str| source.get(name).cloned().unwrap_or_default();
        let own = of_file("encoding");
        let says = vec![
            ("label", label.into()),
            ("view", number.into()),
            ("path", of_file("path")),
            ("encoding", own.clone()),
        ];
        spot.add("textEdit", says);
        let search = Search::default();
        Self { spot, own, search }
    }

    fn flag(self, name: &str, is_on: impl Given<bool>) -> Self {
        self.spot.flag(name, is_on.read() == Some(true));
        self
    }

    /// Breaks long lines; else they are scrolled.
    pub fn wrap(self, is_on: impl Given<bool>) -> Self {
        self.flag("wrap", is_on)
    }

    /// It is only read. What is not saved yet stays editable until it is.
    pub fn read_only(self, is_on: impl Given<bool>) -> Self {
        self.flag("readOnly", is_on)
    }

    /// What the file is read in, such as what the user chose in a `select` of [`encodings`](crate::encodings); without it fdash finds it
    /// out. Another one opens the file anew, once nothing is unsaved: [`is_changed`](crate::screen::TextEdit::is_changed) says when to
    /// disable the choice.
    pub fn encoding(self, chosen: impl Given<ReadAs>) -> Self {
        let chosen = match chosen.read() {
            None => self.own.clone(),
            Some(ReadAs::Automatic) => Value::Null,
            Some(chosen) => chosen.name().into(),
        };
        self.spot.set("encoding", chosen);
        self
    }

    /// What is looked for. When it changes the next match is selected. Nothing is found for an empty text; with `None` the search is over:
    /// `.search(self.is_searching.then_some(&self.find))`.
    pub fn search(mut self, text: impl Given<String>) -> Self {
        self.search.text(text);
        self.tell_search()
    }

    /// Upper and lower case count in the search.
    pub fn match_case(mut self, is_on: impl Given<bool>) -> Self {
        self.search.match_case(is_on);
        self.tell_search()
    }

    /// What [`replace`](crate::screen::TextEdit::replace) and `replace_all` put in the place of a match of the search; it may be empty.
    /// With `None` they do nothing: `.replacement(self.is_replacing.then_some(&self.with))`.
    pub fn replacement(mut self, text: impl Given<String>) -> Self {
        self.search.replacement(text);
        self.tell_search()
    }

    fn tell_search(self) -> Self {
        self.spot.set("search", self.search.tell());
        self
    }
}
