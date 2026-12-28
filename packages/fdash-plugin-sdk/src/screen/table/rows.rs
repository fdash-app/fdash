//! The rows of a table: one list, or groups below each other.
use crate::screen::ui::RowButtons;

/// One list (anything that gives references to rows), or [groups](Self::groups).
pub enum Rows<'r, Item> {
    #[doc(hidden)]
    List(Vec<&'r Item>),
    #[doc(hidden)]
    Groups(Vec<Kept<'r, Item>>),
}

impl<'r, Item, All: IntoIterator<Item = &'r Item>> From<All> for Rows<'r, Item> {
    fn from(rows: All) -> Self {
        Self::List(rows.into_iter().collect())
    }
}

impl<'r, Item> Rows<'r, Item> {
    /// Groups below each other, each with a heading.
    pub fn groups(groups: impl IntoIterator<Item = Group<'r, Item>>) -> Self {
        Self::Groups(groups.into_iter().map(Kept).collect())
    }
}

#[doc(hidden)]
pub struct Kept<'r, Item>(pub(crate) Group<'r, Item>);

/// Rows with a heading above them.
pub struct Group<'r, Item> {
    pub(crate) key: String,
    pub(crate) title: String,
    pub(crate) info: Option<String>,
    pub(crate) rows: Vec<&'r Item>,
    pub(crate) collapsed: Option<bool>,
}

impl<'r, Item> Group<'r, Item> {
    /// `key` says which group it is and never changes for it. `rows`: all of it, also while it is folded.
    pub fn new(
        key: impl ToString,
        title: impl Into<String>,
        rows: impl IntoIterator<Item = &'r Item>,
    ) -> Self {
        Self {
            key: key.to_string(),
            title: title.into(),
            info: None,
            rows: rows.into_iter().collect(),
            collapsed: None,
        }
    }

    /// After the title, such as how many there are.
    pub fn info(mut self, info: impl Into<String>) -> Self {
        self.info = Some(info.into());
        self
    }

    /// Whether it is folded; without it the group does not fold. `on_collapse` of the table hears of a change.
    pub fn collapsed(mut self, is_collapsed: bool) -> Self {
        self.collapsed = Some(is_collapsed);
        self
    }
}

/// Whether a row is selected: `true` and `false`, `None` for a row that cannot be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    Yes,
    No,
    /// Some of what lies below the row is.
    Some,
    Never,
}

impl From<bool> for Selected {
    fn from(is_selected: bool) -> Self {
        if is_selected { Self::Yes } else { Self::No }
    }
}

impl From<Option<bool>> for Selected {
    fn from(is_selected: Option<bool>) -> Self {
        is_selected.map_or(Self::Never, Self::from)
    }
}

impl Selected {
    /// What a heading says of the rows of its group.
    pub(crate) fn of_group(rows: impl Iterator<Item = Self>) -> Self {
        let able: Vec<_> = rows.filter(|one| *one != Self::Never).collect();
        if able.is_empty() {
            Self::Never
        } else if able.iter().all(|one| *one == Self::Yes) {
            Self::Yes
        } else if able.iter().any(|one| *one != Self::No) {
            Self::Some
        } else {
            Self::No
        }
    }

    pub(crate) fn tell(self) -> Option<serde_json::Value> {
        match self {
            Self::Yes => Some(true.into()),
            Self::No => Some(false.into()),
            Self::Some => Some("some".into()),
            Self::Never => None,
        }
    }
}

pub(crate) type Actions<'r, S, Item> = Box<dyn Fn(&mut RowButtons<S>, &'r Item) + 'r>;
pub(crate) type GroupActions<'r, S> = Box<dyn Fn(&mut RowButtons<S>, &str) + 'r>;
