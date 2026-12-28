//! The columns of a table, as an author writes them.
use std::cell::Cell as Shared;
use std::marker::PhantomData;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::cells::{Cell, Shows};
use super::compare::SortKey;
use crate::screen::ui::{Number, Range, number};
use crate::screen::work::{Handled, Work};

/// Writes what was typed into a row.
pub(crate) type Edit<S, Item> = Rc<dyn Fn(&mut Item, &str) -> Work<S>>;
type SortBy<'r, Item> = Box<dyn Fn(&'r Item) -> SortKey + 'r>;

pub(crate) struct ColumnOf<'r, S, Item> {
    /// Its key, or its title.
    pub name: String,
    says: Map<String, Value>,
    pub cell: Rc<dyn Fn(&'r Item) -> Cell + 'r>,
    natural: Option<SortBy<'r, Item>>,
    pub sort: Option<SortBy<'r, Item>>,
    pub editing: Option<Editing<S, Item>>,
    range: Rc<Shared<Range>>,
    is_needed: bool,
}

/// What it takes to edit a cell, which the listener of the table keeps.
pub(crate) struct Editing<S, Item> {
    pub edit: Edit<S, Item>,
    pub can: Option<fn(&Item) -> bool>,
}

impl<S, Item> Clone for Editing<S, Item> {
    fn clone(&self) -> Self {
        Self {
            edit: Rc::clone(&self.edit),
            can: self.can,
        }
    }
}

impl<S, Item> Editing<S, Item> {
    pub fn can(&self, row: &Item) -> bool {
        self.can.is_none_or(|can| can(row))
    }
}

impl<S, Item> ColumnOf<'_, S, Item> {
    pub fn tell(&self) -> Value {
        let mut says = self.says.clone();
        let mut say = |name: &str, value: Value| says.insert(name.to_owned(), value);
        say("key", json!(self.name));
        if self.sort.is_some() {
            say("sortable", true.into());
        }
        if self.editing.is_some() {
            say("editable", true.into());
            let Range { min, max } = self.range.get();
            for (name, end) in [("min", min), ("max", max)] {
                if let Some(end) = end {
                    say(name, number(end));
                }
            }
            if self.is_needed {
                say("required", true.into());
            }
        }
        says.into()
    }
}

/// Where the columns of a table are written. The first one says what a row is.
pub struct Columns<'r, S, Item, Edited> {
    pub(crate) all: Vec<ColumnOf<'r, S, Item>>,
    key: Option<String>,
    pub(crate) edited: PhantomData<Edited>,
}

impl<'r, S: 'static, Item: 'static, Edited> Columns<'r, S, Item, Edited> {
    pub(crate) fn new() -> Self {
        Self {
            all: vec![],
            key: None,
            edited: PhantomData,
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
        let mut says = Map::from_iter([("title".to_owned(), json!(title))]);
        if Shown::IS_NUMBER {
            says.insert("kind".to_owned(), "number".into());
        }
        let column = ColumnOf {
            name: self.key.take().unwrap_or(title),
            says,
            cell: Rc::new(move |row| cell(row).cell()),
            natural: Some(Box::new(move |row| value(row).sort_key())),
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
    all: &'c mut Vec<ColumnOf<'r, S, Item>>,
    at: usize,
    of: PhantomData<(Shown, Edited)>,
}

impl<'r, S: 'static, Item: 'static, Shown: Shows, Edited> Column<'_, 'r, S, Item, Shown, Edited> {
    fn change(self, change: impl FnOnce(&mut ColumnOf<'r, S, Item>)) -> Self {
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
        self.change(|column| column.sort = Some(Box::new(move |row| value(row).into())))
    }
}

/// Of a table whose rows can be edited.
pub struct ToEdit<S, Item>(pub(crate) fn(&mut S) -> &mut [Item]);
/// Of a table that is only read.
pub struct ToRead(pub(crate) ());

impl<S: 'static, Item: 'static, Shown: Shows> Column<'_, '_, S, Item, Shown, ToEdit<S, Item>> {
    /// The cells can be edited. Change the row with what was typed; `Self::refuse("...")` says at the cell why it does not count.
    pub fn on_edit<R: Handled<S>>(
        self,
        handler: impl Fn(&mut Item, Shown::Typed) -> R + 'static,
    ) -> Self {
        self.change(|column| {
            let range = Rc::clone(&column.range);
            let edit = move |row: &mut Item, typed: &str| match Shown::read(range.get(), typed) {
                Ok(typed) => handler(row, typed).into_work(),
                Err(error) => Work::failed(error),
            };
            column.editing = Some(Editing {
                edit: Rc::new(edit),
                can: None,
            });
        })
    }

    /// Whether the cell of a row can be edited, where not all can. After `on_edit`.
    pub fn editable(self, can: fn(&Item) -> bool) -> Self {
        self.change(|column| {
            if let Some(editing) = &mut column.editing {
                editing.can = Some(can);
            }
        })
    }

    /// Values the user may take while a cell is edited; any other one counts too.
    pub fn suggestions(self, all: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let all: Vec<String> = all.into_iter().map(Into::into).collect();
        self.say("suggestions", all)
    }
}

impl<S: 'static, Item: 'static, Shown: Shows> Column<'_, '_, S, Item, Shown, ToEdit<S, Item>>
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
