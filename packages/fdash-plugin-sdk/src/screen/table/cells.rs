//! What a cell of a table shows, and what the user types into it.
use serde_json::Value;

use super::compare::SortKey;
use crate::screen::error::Result;
use crate::screen::ui::{Number, Range, Tone};
use crate::screen::wire::{flag, object};

/// A cell with more to say than its text or its number: `Cell::new("Dune").info("1965")`, `Cell::number(stars).tone(Tone::Warning)`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cell<Shown = String> {
    shown: Shown,
    info: Option<String>,
    tone: Option<Value>,
    is_strong: bool,
    was: Option<String>,
    error: Option<String>,
}

impl Cell {
    pub fn new(text: impl Into<String>) -> Self {
        Self::of(text.into())
    }
}

impl<N: Number> Cell<N> {
    /// Its column is one of numbers: they stand at the right, are sorted by their value, and what the user types there is a number.
    pub fn number(number: N) -> Self {
        Self::of(number)
    }
}

impl<Shown> Cell<Shown> {
    fn of(shown: Shown) -> Self {
        Self {
            shown,
            info: None,
            tone: None,
            is_strong: false,
            was: None,
            error: None,
        }
    }

    /// A second line.
    pub fn info(mut self, info: impl Into<String>) -> Self {
        self.info = Some(info.into());
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone.into());
        self
    }

    /// It counts more than the cells around it.
    pub fn strong(mut self) -> Self {
        self.is_strong = true;
        self
    }

    /// The value before, where the cell shows a change.
    pub fn was(mut self, before: impl Into<String>) -> Self {
        self.was = Some(before.into());
        self
    }

    /// What is wrong with the value, if anything.
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    fn map<Other>(self, shown: impl FnOnce(Shown) -> Other) -> Cell<Other> {
        Cell {
            shown: shown(self.shown),
            info: self.info,
            tone: self.tone,
            is_strong: self.is_strong,
            was: self.was,
            error: self.error,
        }
    }
}

impl Cell {
    pub(crate) fn text(&self) -> &str {
        &self.shown
    }

    /// `refused`: why the last edit of the cell did not count. `is_fixed`: it cannot be edited, though its column can.
    pub(crate) fn tell(self, refused: Option<String>, is_fixed: bool) -> Value {
        let is_refused = refused.is_some();
        let mut says = object(vec![
            ("info", self.info.into()),
            ("tone", self.tone.into()),
            ("strong", flag(self.is_strong)),
            ("was", self.was.into()),
            ("error", refused.or(self.error).into()),
            ("refused", flag(is_refused)),
            ("readOnly", flag(is_fixed)),
        ]);
        if says.is_empty() {
            return self.shown.into();
        }
        says.insert("text".to_owned(), self.shown.into());
        says.into()
    }
}

/// What the value of a column may be. Its type is also that of what the user types there.
#[diagnostic::on_unimplemented(
    message = "a cell cannot show `{Self}`",
    note = "a column answers a text, a number, an `Option` of one, or a `Cell` with more to say"
)]
pub trait Shows {
    type Typed: 'static;
    #[doc(hidden)]
    const IS_NUMBER: bool = false;
    /// Only of numbers.
    #[doc(hidden)]
    const IS_NEEDED: bool = false;
    #[doc(hidden)]
    fn range() -> Range {
        Range::default()
    }
    #[doc(hidden)]
    fn cell(self) -> Cell;
    #[doc(hidden)]
    fn sort_key(&self) -> SortKey;
    #[doc(hidden)]
    fn read(range: Range, typed: &str) -> Result<Self::Typed>;
}

macro_rules! texts {
    ($($type:ty, $text:ident => $shown:expr;)+) => {$(
        impl Shows for $type {
            type Typed = String;

            fn cell(self) -> Cell {
                let $text = &self;
                Cell::new($shown)
            }

            fn sort_key(&self) -> SortKey {
                let $text = self;
                SortKey::from($shown)
            }

            fn read(_: Range, typed: &str) -> Result<String> {
                Ok(typed.to_owned())
            }
        }
    )+};
}
texts! {
    &str, text => *text;
    &String, text => text.as_str();
    String, text => text.as_str();
    Option<&str>, text => text.unwrap_or_default();
    Option<&String>, text => text.map_or("", String::as_str);
    &Option<String>, text => text.as_deref().unwrap_or_default();
    Option<String>, text => text.as_deref().unwrap_or_default();
}

impl Shows for Cell {
    type Typed = String;

    fn cell(self) -> Cell {
        self
    }

    fn sort_key(&self) -> SortKey {
        self.text().into()
    }

    fn read(_: Range, typed: &str) -> Result<String> {
        Ok(typed.to_owned())
    }
}

impl<N: Number> Shows for Cell<N> {
    type Typed = N;
    const IS_NUMBER: bool = true;
    const IS_NEEDED: bool = N::IS_NEEDED;

    fn range() -> Range {
        Range::of::<N>()
    }

    fn cell(self) -> Cell {
        self.map(N::shown)
    }

    fn sort_key(&self) -> SortKey {
        self.shown.into()
    }

    fn read(range: Range, typed: &str) -> Result<N> {
        range.read(typed)
    }
}

impl<N: Number> Shows for N {
    type Typed = N;
    const IS_NUMBER: bool = true;
    const IS_NEEDED: bool = N::IS_NEEDED;

    fn range() -> Range {
        Range::of::<N>()
    }

    fn cell(self) -> Cell {
        Cell::new(self.shown())
    }

    fn sort_key(&self) -> SortKey {
        (*self).into()
    }

    fn read(range: Range, typed: &str) -> Result<N> {
        range.read(typed)
    }
}
