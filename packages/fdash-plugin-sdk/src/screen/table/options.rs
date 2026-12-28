//! A table while its options are given. It is described when the statement ends.
use std::any::Any;
use std::marker::PhantomData;

use super::columns::{ColumnOf, Columns, ToEdit};
use super::describe::describe;
use super::rows::{AnyRows, KeyOf, Of, Row, Rows, Selected, about};
use crate::screen::erased::hears;
use crate::screen::ui::{Buttons, OfRow, Picture, PictureShape, RowButtons, Spot, buttons_of};
use crate::screen::work::{Handled, Hears};

/// How rows are selected; `selected` and `on_select` are the same for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// Rows have a box, for what a job is to take. So it is without `selection`.
    Ticks,
    /// As in a file list, for the next command.
    Rows,
}

/// Answers one of the rows that the screen has, by its place, to change it.
pub(crate) type RowsOf = Box<dyn Fn(&mut dyn Any, usize) -> Option<&mut dyn Any>>;

pub(crate) fn rows_of<S: 'static, Item: 'static>(all: fn(&mut S) -> &mut [Item]) -> RowsOf {
    Box::new(move |state, at| {
        let row = all(state.downcast_mut()?).get_mut(at)?;
        Some(row)
    })
}

type Says<'r, Is> = Option<Box<dyn Fn(Row<'r>) -> Is + 'r>>;

type GroupActions<'r> = Box<dyn Fn(&str) -> Vec<OfRow> + 'r>;

#[derive(Default)]
pub(crate) struct Options<'r> {
    pub label: String,
    pub columns: Vec<ColumnOf<'r>>,
    /// Only of a table that can be edited.
    pub rows_of: Option<RowsOf>,
    pub selection: Option<Selection>,
    pub selected: Says<'r, Selected>,
    pub on_select: Option<Hears<(Vec<String>, bool)>>,
    pub menu: Option<Vec<String>>,
    pub on_edited: Option<Hears<Vec<String>>>,
    pub on_open: Option<Hears<String>>,
    pub opens: Says<'r, bool>,
    pub actions: Says<'r, Vec<OfRow>>,
    pub group_actions: Option<GroupActions<'r>>,
    pub picture: Says<'r, Option<Picture>>,
    pub level: Says<'r, usize>,
    pub collapsed: Says<'r, Option<bool>>,
    pub on_collapse: Option<Hears<(String, bool)>>,
    pub cursor: Option<String>,
    pub on_cursor: Option<Hears<String>>,
    pub pictures: Option<PictureShape>,
    pub empty: Option<String>,
    pub empty_text: Option<String>,
    pub empty_actions: Option<Vec<String>>,
}

/// A table while its options are given. `Edited`: whether its cells can be edited.
pub struct Table<'r, S, Item, Edited> {
    table: AnyTable<'r>,
    of: Of<'r, S, Item, Edited>,
}

/// Is described when it is dropped.
struct AnyTable<'r> {
    spot: Spot,
    rows: Option<AnyRows<'r>>,
    key: Option<KeyOf>,
    options: Options<'r>,
}

impl Drop for AnyTable<'_> {
    fn drop(&mut self) {
        if let (Some(rows), Some(key)) = (self.rows.take(), self.key.take()) {
            let options = std::mem::take(&mut self.options);
            describe(&mut self.spot, rows, key, options);
        }
    }
}

impl<'r, S: 'static, Item: 'static, Edited> Table<'r, S, Item, Edited> {
    pub(crate) fn new<K: ToString + ?Sized + 'static>(
        spot: Spot,
        label: String,
        rows: Rows<'r, Item>,
        key: fn(&Item) -> &K,
        rows_of: Option<RowsOf>,
    ) -> Self {
        let key = move |row: Row| {
            let row = row.downcast_ref();
            row.map_or_else(String::new, |row| key(row).to_string())
        };
        let options = Options {
            label,
            rows_of,
            ..Options::default()
        };
        let table = AnyTable {
            spot,
            rows: Some(rows.0),
            key: Some(Box::new(key)),
            options,
        };
        Self {
            table,
            of: PhantomData,
        }
    }

    pub fn columns(mut self, write: impl FnOnce(&mut Columns<'r, S, Item, Edited>)) -> Self {
        let mut columns = Columns::new();
        write(&mut columns);
        self.table.options.columns = columns.all;
        self
    }

    fn buttons(&self, place: &str, write: impl FnOnce(&mut Buttons<S>)) -> Vec<String> {
        buttons_of(&self.table.spot, place, None, write)
    }

    /// Shown when there are no rows.
    pub fn empty(mut self, title: impl Into<String>) -> Self {
        self.table.options.empty = Some(title.into());
        self
    }

    /// More about that, below the title that `empty` gives.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.table.options.empty_text = Some(text.into());
        self
    }

    /// Buttons that stand there too.
    pub fn empty_actions(mut self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        self.table.options.empty_actions = Some(self.buttons("", buttons));
        self
    }

    /// Whether a row is selected; `None` for a row that cannot be. The handler gets the keys of the rows.
    pub fn selected<Is: Into<Selected>, R: Handled<S>>(
        mut self,
        is: impl Fn(&'r Item) -> Is + 'r,
        on_select: impl Fn(&mut S, Vec<String>, bool) -> R + 'static,
    ) -> Self {
        self.table.options.selected = Some(about(move |row| is(row).into()));
        self.table.options.on_select = Some(hears(move |state, (keys, is_selected)| {
            on_select(state, keys, is_selected)
        }));
        self
    }

    pub fn selection(mut self, how: Selection) -> Self {
        self.table.options.selection = Some(how);
        self
    }

    /// Buttons for the selected rows, in the menu of the rows (a right click, the menu key).
    pub fn menu(mut self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        self.table.options.menu = Some(self.buttons(".menu", buttons));
        self
    }

    /// Enter, a double-click or a tap on a row.
    pub fn on_open<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> Self {
        self.table.options.on_open = Some(hears(handler));
        self
    }

    /// Whether a row opens; without it all do.
    pub fn opens(mut self, does: impl Fn(&'r Item) -> bool + 'r) -> Self {
        self.table.options.opens = Some(about(does));
        self
    }

    /// Buttons for one row. Their handlers get its key.
    pub fn actions(mut self, buttons: impl Fn(&mut RowButtons<S>, &'r Item) + 'r) -> Self {
        self.table.options.actions = Some(about(move |row| {
            let mut own = RowButtons::new();
            buttons(&mut own, row);
            own.end()
        }));
        self
    }

    /// Buttons at the heading of a group, which is given by its key. Their handlers get it too.
    pub fn group_actions(mut self, buttons: impl Fn(&mut RowButtons<S>, &str) + 'r) -> Self {
        self.table.options.group_actions = Some(Box::new(move |key| {
            let mut own = RowButtons::new();
            buttons(&mut own, key);
            own.end()
        }));
        self
    }

    pub fn picture(mut self, of: impl Fn(&'r Item) -> Option<Picture> + 'r) -> Self {
        self.table.options.picture = Some(about(of));
        self
    }

    /// The room for `picture`.
    pub fn pictures(mut self, shape: PictureShape) -> Self {
        self.table.options.pictures = Some(shape);
        self
    }

    /// A row with a larger level lies below the last one with a smaller, as in a tree.
    pub fn level(mut self, of: impl Fn(&'r Item) -> usize + 'r) -> Self {
        self.table.options.level = Some(about(of));
        self
    }

    /// Whether what lies below a row is folded; `None` when nothing does. Leave the folded rows out.
    pub fn collapsed(mut self, is: impl Fn(&'r Item) -> Option<bool> + 'r) -> Self {
        self.table.options.collapsed = Some(about(is));
        self
    }

    /// The user folds a row or a group, or unfolds it; the handler gets its key.
    pub fn on_collapse<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, String, bool) -> R + 'static,
    ) -> Self {
        self.table.options.on_collapse = Some(hears(move |state, (key, is_collapsed)| {
            handler(state, key, is_collapsed)
        }));
        self
    }

    /// The key of the row to go to. It counts when it becomes another one; otherwise the user moves the cursor.
    pub fn cursor(mut self, key: Option<impl ToString>) -> Self {
        self.table.options.cursor = key.map(|key| key.to_string());
        self
    }

    /// The cursor moved to a row.
    pub fn on_cursor<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> Self {
        self.table.options.on_cursor = Some(hears(handler));
        self
    }
}

impl<S: 'static, Item: 'static> Table<'_, S, Item, ToEdit> {
    /// After cells were edited, once for all that one step of the user changed (many when they pasted): the place to save them, or to
    /// keep them as one step to undo. It gets the keys of the rows, without those that were refused.
    pub fn on_edited<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, Vec<String>) -> R + 'static,
    ) -> Self {
        self.table.options.on_edited = Some(hears(handler));
        self
    }
}
