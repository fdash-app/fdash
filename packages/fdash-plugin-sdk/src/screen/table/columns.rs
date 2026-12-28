//! The columns of a table, as an author writes them.
use std::any::Any;
use std::cell::Cell as Shared;
use std::marker::PhantomData;
use std::rc::Rc;

use serde_json::{Map, Value};

use super::cells::{Cell, Shows};
use super::compare::SortKey;
use super::rows::{Of, Row, about};
use crate::screen::ui::{Number, Range, number};
use crate::screen::wire::{extend, flag, object};
use crate::screen::work::{AnyWork, Handled};

type Edit = Box<dyn Fn(&mut dyn Any, &str) -> AnyWork>;
type Can = Box<dyn Fn(Row) -> bool>;
type SortBy<'r> = Box<dyn Fn(Row<'r>) -> SortKey + 'r>;

pub(crate) struct ColumnOf<'r> {
    /// Its key, or its title.
    pub name: String,
    says: Map<String, Value>,
    pub cell: Box<dyn Fn(Row<'r>) -> Cell + 'r>,
    natural: Option<SortBy<'r>>,
    pub sort: Option<SortBy<'r>>,
    pub editing: Option<Editing>,
    range: Rc<Shared<Range>>,
    is_needed: bool,
}

/// What it takes to edit a cell, which the listener of the table keeps.
pub(crate) struct Editing {
    /// Writes what was typed into a row.
    pub edit: Edit,
    can: Option<Can>,
}

impl Editing {
    pub fn can(&self, row: Row) -> bool {
        self.can.as_ref().is_none_or(|can| can(row))
    }
}

impl ColumnOf<'_> {
    pub fn tell(&self) -> Value {
        let mut says = self.says.clone();
        let mut more = vec![
            ("key", self.name.as_str().into()),
            ("sortable", flag(self.sort.is_some())),
        ];
        if self.editing.is_some() {
            let Range { min, max } = self.range.get();
            more.extend([
                ("editable", true.into()),
                ("min", min.map(number).into()),
                ("max", max.map(number).into()),
                ("required", flag(self.is_needed)),
            ]);
        }
        extend(&mut says, object(more));
        says.into()
    }
}

/// Where the columns of a table are written. The first one says what a row is.
pub struct Columns<'r, S, Item, Edited> {
    pub(crate) all: Vec<ColumnOf<'r>>,
    key: Option<String>,
    of: Of<'r, S, Item, Edited>,
}

impl<'r, S: 'static, Item: 'static, Edited> Columns<'r, S, Item, Edited> {
    pub(crate) fn new() -> Self {
        Self {
            all: vec![],
            key: None,
            of: PhantomData,
        }
    }

    /// Names the next column where two have one title.
    #[must_use = "a key belongs to the column that is written with it"]
    pub fn key(&mut self, key: impl ToString) -> &mut Self {
        self.key = Some(key.to_string());
        self
    }

    /// `value` says what the cell of a row shows: a text, a number, an `Option` of one, or a [`Cell`](super::Cell) with more to say.
    /// Numbers stand at the right.
    pub fn column<Shown: Shows + 'r>(
        &mut self,
        title: impl Into<String>,
        value: impl Fn(&'r Item) -> Shown + 'r,
    ) -> Column<'_, 'r, S, Item, Shown, Edited> {
        let title = title.into();
        let value = Rc::new(value);
        let cell = Rc::clone(&value);
        let kind = Shown::IS_NUMBER.then_some("number");
        let says = object(vec![
            ("title", title.as_str().into()),
            ("kind", kind.into()),
        ]);
        let column = ColumnOf {
            name: self.key.take().unwrap_or(title),
            says,
            cell: about(move |row| cell(row).cell()),
            natural: Some(about(move |row| value(row).sort_key())),
            sort: None,
            editing: None,
            range: Rc::new(Shared::new(Shown::range())),
            is_needed: Shown::IS_NEEDED,
        };
        let at = self.all.len();
        self.all.push(column);
        Column {
            all: &mut self.all,
            at,
            of: PhantomData,
        }
    }
}

/// A column while its options are given.
pub struct Column<'c, 'r, S, Item, Shown, Edited> {
    all: &'c mut Vec<ColumnOf<'r>>,
    at: usize,
    of: Of<'r, S, Item, (Shown, Edited)>,
}

impl<'r, S: 'static, Item: 'static, Shown: Shows, Edited> Column<'_, 'r, S, Item, Shown, Edited> {
    fn change(self, change: impl FnOnce(&mut ColumnOf<'r>)) -> Self {
        if let Some(column) = self.all.get_mut(self.at) {
            change(column);
        }
        self
    }

    fn say(self, name: &str, value: impl Into<Value>) -> Self {
        let value = value.into();
        self.change(|column| {
            column.says.insert(name.to_owned(), value);
        })
    }

    /// No wider than what it shows.
    pub fn fit(self) -> Self {
        self.say("width", "fit")
    }

    /// It gets most of the room.
    pub fn wide(self) -> Self {
        self.say("width", "wide")
    }

    /// In a narrow tab it stands on the second line of the first column.
    pub fn below(self) -> Self {
        self.say("narrow", "below")
    }

    /// In a narrow tab it is left out.
    pub fn hides(self) -> Self {
        self.say("narrow", "hide")
    }

    /// Its texts are paths: what does not fit is left out in the middle.
    pub fn path(self) -> Self {
        self.say("kind", "path")
    }

    /// The user can sort by what the cells show. The rows of each group are sorted among themselves.
    pub fn sort(self) -> Self {
        self.change(|column| column.sort = column.natural.take())
    }

    /// The user can sort by the column, and the rows go by this value: `.sort_by(|file| file.size)`.
    pub fn sort_by<By: Into<SortKey>>(self, value: impl Fn(&'r Item) -> By + 'r) -> Self {
        self.change(|column| column.sort = Some(about(move |row| value(row).into())))
    }
}

/// Of a table whose rows can be edited.
pub struct ToEdit(());
/// Of a table that is only read.
pub struct ToRead(());

impl<S: 'static, Item: 'static, Shown: Shows> Column<'_, '_, S, Item, Shown, ToEdit> {
    /// The cells can be edited. Change the row with what was typed; `Self::refuse("...")` says at the cell why it does not count.
    pub fn on_edit<R: Handled<S>>(
        self,
        handler: impl Fn(&mut Item, Shown::Typed) -> R + 'static,
    ) -> Self {
        self.change(|column| {
            let range = Rc::clone(&column.range);
            let edit = move |row: &mut dyn Any, typed: &str| match Shown::read(range.get(), typed) {
                Ok(typed) => {
                    let row = row.downcast_mut();
                    row.map_or(AnyWork::Nothing, |row| handler(row, typed).into_work().0)
                }
                Err(error) => AnyWork::Failed(error),
            };
            column.editing = Some(Editing {
                edit: Box::new(edit),
                can: None,
            });
        })
    }

    /// Whether the cell of a row can be edited, where not all can. After `on_edit`.
    pub fn editable(self, can: fn(&Item) -> bool) -> Self {
        self.change(|column| {
            if let Some(editing) = &mut column.editing {
                editing.can = Some(Box::new(move |row| row.downcast_ref().is_some_and(can)));
            }
        })
    }

    /// Values the user may take while a cell is edited; any other one counts too.
    pub fn suggestions(self, all: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let all: Vec<String> = all.into_iter().map(Into::into).collect();
        self.say("suggestions", all)
    }
}

impl<S: 'static, Item: 'static, Shown: Shows> Column<'_, '_, S, Item, Shown, ToEdit>
where
    Shown::Typed: Number,
{
    /// The least number that counts; 0 without it where the type has no sign.
    pub fn min(self, least: Shown::Typed) -> Self {
        self.change(|column| {
            let range = column.range.get();
            let min = least.told();
            column.range.set(Range { min, ..range });
        })
    }

    pub fn max(self, most: Shown::Typed) -> Self {
        self.change(|column| {
            let range = column.range.get();
            let max = most.told();
            column.range.set(Range { max, ..range });
        })
    }
}
