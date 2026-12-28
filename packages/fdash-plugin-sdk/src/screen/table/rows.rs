//! The rows of a table: one list, or groups below each other.
use std::any::Any;
use std::marker::PhantomData;

/// A row without its type: what is done with rows is made once for all tables of a plugin.
pub(crate) type Row<'r> = &'r dyn Any;
/// Marks what is written for rows of the type `Item` in the screen `S`, and what else its type says.
pub(crate) type Of<'r, S, Item, More> = PhantomData<(fn(&mut S, &'r Item), More)>;
pub(crate) type KeyOf = Box<dyn Fn(Row) -> String>;

/// What an author says about a row, for who does not know its type. A table has rows of one type only.
pub(crate) fn about<'r, Item: 'static, Said: Default>(
    say: impl Fn(&'r Item) -> Said + 'r,
) -> Box<dyn Fn(Row<'r>) -> Said + 'r> {
    Box::new(move |row| row.downcast_ref().map(&say).unwrap_or_default())
}

/// One list (anything that gives references to rows), or [groups](Self::groups).
pub struct Rows<'r, Item>(pub(crate) AnyRows<'r>, PhantomData<&'r Item>);

pub(crate) enum AnyRows<'r> {
    List(Vec<Row<'r>>),
    Groups(Vec<AnyGroup<'r>>),
}

fn all_of<'r, Item: 'static>(rows: impl IntoIterator<Item = &'r Item>) -> Vec<Row<'r>> {
    rows.into_iter().map(|row| row as Row<'r>).collect()
}

impl<'r, Item: 'static, All: IntoIterator<Item = &'r Item>> From<All> for Rows<'r, Item> {
    fn from(rows: All) -> Self {
        Self(AnyRows::List(all_of(rows)), PhantomData)
    }
}

impl<'r, Item> Rows<'r, Item> {
    /// Groups below each other, each with a heading.
    pub fn groups(groups: impl IntoIterator<Item = Group<'r, Item>>) -> Self {
        let groups = groups.into_iter().map(|group| group.0).collect();
        Self(AnyRows::Groups(groups), PhantomData)
    }
}

/// Rows with a heading above them.
pub struct Group<'r, Item>(AnyGroup<'r>, PhantomData<&'r Item>);

pub(crate) struct AnyGroup<'r> {
    pub key: String,
    pub title: String,
    pub info: Option<String>,
    pub rows: Vec<Row<'r>>,
    pub collapsed: Option<bool>,
}

impl<'r, Item: 'static> Group<'r, Item> {
    /// `key` says which group it is and never changes for it. `rows`: all of it, also while it is folded.
    pub fn new(
        key: impl ToString,
        title: impl Into<String>,
        rows: impl IntoIterator<Item = &'r Item>,
    ) -> Self {
        let group = AnyGroup {
            key: key.to_string(),
            title: title.into(),
            info: None,
            rows: all_of(rows),
            collapsed: None,
        };
        Self(group, PhantomData)
    }

    /// After the title, such as how many there are.
    pub fn info(mut self, info: impl Into<String>) -> Self {
        self.0.info = Some(info.into());
        self
    }

    /// Whether it is folded; without it the group does not fold. `on_collapse` of the table hears of a change.
    pub fn collapsed(mut self, is_collapsed: bool) -> Self {
        self.0.collapsed = Some(is_collapsed);
        self
    }
}

/// Whether a row is selected: `true` and `false`, `None` for a row that cannot be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Selected {
    Yes,
    No,
    /// Some of what lies below the row is.
    Some,
    #[default]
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
        let mut all = Self::Never;
        for one in rows.filter(|one| *one != Self::Never) {
            all = match all {
                Self::Never => one,
                all if all == one => all,
                _ => Self::Some,
            };
        }
        all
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
