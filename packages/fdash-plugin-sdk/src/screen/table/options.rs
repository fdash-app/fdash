//! A table while its options are given. It is described when the statement ends.
use std::rc::Rc;

use serde_json::Value;

use super::columns::{ColumnOf, Columns, ToEdit, ToRead};
use super::describe::describe;
use super::rows::{Actions, GroupActions, Rows, Selected};
use crate::screen::ui::{Buttons, Picture, PictureShape, RowButtons, Spot, buttons_of};
use crate::screen::work::{Handled, Work};

/// How rows are selected; `selected` and `on_select` are the same for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// Rows have a box, for what a job is to take. So it is without `selection`.
    Ticks,
    /// As in a file list, for the next command.
    Rows,
}

pub(crate) type OfAll<S, Item> = fn(&mut S) -> &mut [Item];

mod sealed {
    pub trait Sealed {}
}

/// Whether the cells of a table can be edited.
pub trait Editable<S, Item>: sealed::Sealed {
    #[doc(hidden)]
    fn all(&self) -> Option<OfAll<S, Item>>;
}

impl sealed::Sealed for ToRead {}
impl<S, Item> sealed::Sealed for ToEdit<S, Item> {}

impl<S, Item> Editable<S, Item> for ToRead {
    fn all(&self) -> Option<OfAll<S, Item>> {
        None
    }
}

impl<S, Item> Editable<S, Item> for ToEdit<S, Item> {
    fn all(&self) -> Option<OfAll<S, Item>> {
        Some(self.0)
    }
}

pub(crate) type OnRow<S> = Rc<dyn Fn(&mut S, String) -> Work<S>>;
pub(crate) type OnRows<S> = Rc<dyn Fn(&mut S, Vec<String>) -> Work<S>>;
pub(crate) type OnSome<S> = Rc<dyn Fn(&mut S, Vec<String>, bool) -> Work<S>>;
pub(crate) type OnFold<S> = Rc<dyn Fn(&mut S, String, bool) -> Work<S>>;
type Of<'r, Item, Is> = Option<Box<dyn Fn(&'r Item) -> Is + 'r>>;

pub(crate) struct Options<'r, S, Item> {
    pub label: String,
    pub columns: Vec<ColumnOf<'r, S, Item>>,
    pub selection: Option<Selection>,
    pub selected: Of<'r, Item, Selected>,
    pub on_select: Option<OnSome<S>>,
    pub menu: Option<Vec<String>>,
    pub on_edited: Option<OnRows<S>>,
    pub on_open: Option<OnRow<S>>,
    pub opens: Of<'r, Item, bool>,
    pub actions: Option<Actions<'r, S, Item>>,
    pub group_actions: Option<GroupActions<'r, S>>,
    pub picture: Of<'r, Item, Option<Picture>>,
    pub level: Of<'r, Item, usize>,
    pub collapsed: Of<'r, Item, Option<bool>>,
    pub on_collapse: Option<OnFold<S>>,
    pub cursor: Option<String>,
    pub on_cursor: Option<OnRow<S>>,
    pub pictures: Option<PictureShape>,
    pub empty: Option<Value>,
    pub empty_text: Option<Value>,
    pub empty_actions: Option<Vec<String>>,
}

impl<S, Item> Options<'_, S, Item> {
    fn new(label: String) -> Self {
        Self {
            label,
            columns: vec![],
            selection: None,
            selected: None,
            on_select: None,
            menu: None,
            on_edited: None,
            on_open: None,
            opens: None,
            actions: None,
            group_actions: None,
            picture: None,
            level: None,
            collapsed: None,
            on_collapse: None,
            cursor: None,
            on_cursor: None,
            pictures: None,
            empty: None,
            empty_text: None,
            empty_actions: None,
        }
    }
}

/// A table while its options are given.
pub struct Table<'r, S: 'static, Item: 'static, K: ToString + ?Sized + 'static, E>
where
    E: Editable<S, Item>,
{
    spot: Spot<S>,
    rows: Rows<'r, Item>,
    key: fn(&Item) -> &K,
    editable: E,
    options: Options<'r, S, Item>,
}

impl<S: 'static, Item: 'static, K: ToString + ?Sized + 'static, E> Drop for Table<'_, S, Item, K, E>
where
    E: Editable<S, Item>,
{
    fn drop(&mut self) {
        let rows = std::mem::replace(&mut self.rows, Rows::List(vec![]));
        let options = std::mem::replace(&mut self.options, Options::new(String::new()));
        describe(&mut self.spot, rows, self.key, self.editable.all(), options);
    }
}

impl<'r, S: 'static, Item: 'static, K: ToString + ?Sized + 'static, E> Table<'r, S, Item, K, E>
where
    E: Editable<S, Item>,
{
    pub(crate) fn new(
        spot: Spot<S>,
        label: String,
        rows: Rows<'r, Item>,
        key: fn(&Item) -> &K,
        editable: E,
    ) -> Self {
        Self {
            spot,
            rows,
            key,
            editable,
            options: Options::new(label),
        }
    }

    pub fn columns(mut self, write: impl FnOnce(&mut Columns<'r, S, Item, E>)) -> Self {
        let mut columns = Columns::new();
        write(&mut columns);
        self.options.columns = columns.all;
        self
    }

    /// Shown when there are no rows.
    pub fn empty(mut self, title: impl Into<String>) -> Self {
        self.options.empty = Some(title.into().into());
        self
    }

    /// More about that, below the title that `empty` gives.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.options.empty_text = Some(text.into().into());
        self
    }

    /// Buttons that stand there too.
    pub fn empty_actions(mut self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        self.options.empty_actions = Some(buttons_of(&self.spot, "", None, buttons));
        self
    }

    /// Whether a row is selected; `None` for a row that cannot be. The handler gets the keys of the rows.
    pub fn selected<Is: Into<Selected>, R: Handled<S>>(
        mut self,
        is: impl Fn(&'r Item) -> Is + 'r,
        on_select: impl Fn(&mut S, Vec<String>, bool) -> R + 'static,
    ) -> Self {
        self.options.selected = Some(Box::new(move |row| is(row).into()));
        self.options.on_select = Some(Rc::new(move |state, keys, is_selected| {
            on_select(state, keys, is_selected).into_work()
        }));
        self
    }

    pub fn selection(mut self, how: Selection) -> Self {
        self.options.selection = Some(how);
        self
    }

    /// Buttons for the selected rows, in the menu of the rows (a right click, the menu key).
    pub fn menu(mut self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        self.options.menu = Some(buttons_of(&self.spot, ".menu", None, buttons));
        self
    }

    /// Enter, a double-click or a tap on a row.
    pub fn on_open<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> Self {
        self.options.on_open = Some(Rc::new(move |state, key| handler(state, key).into_work()));
        self
    }

    /// Whether a row opens; without it all do.
    pub fn opens(mut self, does: impl Fn(&'r Item) -> bool + 'r) -> Self {
        self.options.opens = Some(Box::new(does));
        self
    }

    /// Buttons for one row. Their handlers get its key.
    pub fn actions(mut self, buttons: impl Fn(&mut RowButtons<S>, &'r Item) + 'r) -> Self {
        self.options.actions = Some(Box::new(buttons));
        self
    }

    /// Buttons at the heading of a group, which is given by its key. Their handlers get it too.
    pub fn group_actions(mut self, buttons: impl Fn(&mut RowButtons<S>, &str) + 'r) -> Self {
        self.options.group_actions = Some(Box::new(buttons));
        self
    }

    pub fn picture(mut self, of: impl Fn(&'r Item) -> Option<Picture> + 'r) -> Self {
        self.options.picture = Some(Box::new(of));
        self
    }

    /// The room for `picture`.
    pub fn pictures(mut self, shape: PictureShape) -> Self {
        self.options.pictures = Some(shape);
        self
    }

    /// A row with a larger level lies below the last one with a smaller, as in a tree.
    pub fn level(mut self, of: impl Fn(&'r Item) -> usize + 'r) -> Self {
        self.options.level = Some(Box::new(of));
        self
    }

    /// Whether what lies below a row is folded; `None` when nothing does. Leave the folded rows out.
    pub fn collapsed(mut self, is: impl Fn(&'r Item) -> Option<bool> + 'r) -> Self {
        self.options.collapsed = Some(Box::new(is));
        self
    }

    /// The user folds a row or a group, or unfolds it; the handler gets its key.
    pub fn on_collapse<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, String, bool) -> R + 'static,
    ) -> Self {
        self.options.on_collapse = Some(Rc::new(move |state, key, is_collapsed| {
            handler(state, key, is_collapsed).into_work()
        }));
        self
    }

    /// The key of the row to go to. It counts when it becomes another one; otherwise the user moves the cursor.
    pub fn cursor(mut self, key: Option<impl ToString>) -> Self {
        self.options.cursor = key.map(|key| key.to_string());
        self
    }

    /// The cursor moved to a row.
    pub fn on_cursor<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> Self {
        self.options.on_cursor = Some(Rc::new(move |state, key| handler(state, key).into_work()));
        self
    }
}

impl<S: 'static, Item: 'static, K: ToString + ?Sized + 'static>
    Table<'_, S, Item, K, ToEdit<S, Item>>
{
    /// After cells were edited, once for all that one step of the user changed (many when they pasted): the place to save them, or to
    /// keep them as one step to undo. It gets the keys of the rows, without those that were refused.
    pub fn on_edited<R: Handled<S>>(
        mut self,
        handler: impl Fn(&mut S, Vec<String>) -> R + 'static,
    ) -> Self {
        self.options.on_edited = Some(Rc::new(move |state, keys| handler(state, keys).into_work()));
        self
    }
}
