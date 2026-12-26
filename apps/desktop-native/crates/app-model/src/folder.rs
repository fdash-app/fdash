//! What a tab showing a folder knows, and how it changes: its history, trail, cursor, marks and view options.

use std::collections::HashSet;

use fdash_domain::{EntryName, VfsPath};

use crate::place::{Place, trail_after};

/// Most places kept per direction of the history.
pub const HISTORY_LIMIT: usize = 100;

/// Names a row of a listing: an entry (a root by its id), or the row that leads to the parent folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RowName {
    Parent,
    Entry(EntryName),
}

impl RowName {
    pub fn entry(&self) -> Option<&EntryName> {
        match self {
            Self::Parent => None,
            Self::Entry(name) => Some(name),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Ext,
    Size,
    Mtime,
}

impl SortKey {
    pub const ALL: [Self; 4] = [Self::Name, Self::Ext, Self::Size, Self::Mtime];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Ext => "ext",
            Self::Size => "size",
            Self::Mtime => "mtime",
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.as_str() == text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub key: SortKey,
    pub descending: bool,
}

impl Sort {
    /// The order after the user chose `key`: the same key again turns the direction.
    pub fn chosen(self, key: SortKey) -> Self {
        Self {
            key,
            descending: self.key == key && !self.descending,
        }
    }
}

/// How a folder is shown in a new tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewOptions {
    pub sort: Sort,
    pub show_hidden: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            sort: Sort {
                key: SortKey::Name,
                descending: false,
            },
            show_hidden: false,
        }
    }
}

/// How marks change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkMode {
    Replace,
    Add,
    Remove,
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTab {
    pub place: Place,
    pub back: Vec<Place>,
    pub forward: Vec<Place>,
    pub marked: HashSet<EntryName>,
    /// `None` until the user moved it: the list then shows it on its first entry.
    pub cursor: Option<RowName>,
    pub options: ViewOptions,
    /// The deepest folder of the path row: the place, or one below it the tab was in before.
    pub trail: Place,
}

impl FolderTab {
    pub fn new(place: Place, options: ViewOptions, cursor: Option<RowName>) -> Self {
        Self {
            trail: place.clone(),
            place,
            back: Vec::new(),
            forward: Vec::new(),
            marked: HashSet::new(),
            cursor,
            options,
        }
    }

    /// Shows another place; staying in the same one changes nothing. A fresh trail forgets the deeper folders.
    pub fn go(&mut self, place: Place, cursor: Option<RowName>, fresh_trail: bool) {
        if place == self.place {
            return;
        }
        push_limited(&mut self.back, self.place.clone());
        self.forward.clear();
        if fresh_trail {
            self.trail = place.clone();
        }
        self.arrive(place, cursor);
    }

    pub fn go_back(&mut self) {
        let Some(previous) = self.back.pop() else {
            return;
        };
        push_limited(&mut self.forward, self.place.clone());
        // Back to the parent: the cursor on the folder just left.
        let left = self.place.as_ref();
        let parent = left.and_then(VfsPath::parent);
        let name = left.and_then(VfsPath::name).cloned();
        let cursor = name.filter(|_| parent.is_some() && parent == previous);
        self.arrive(previous, cursor.map(RowName::Entry));
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.forward.pop() {
            push_limited(&mut self.back, self.place.clone());
            self.arrive(next, None);
        }
    }

    fn arrive(&mut self, place: Place, cursor: Option<RowName>) {
        self.trail = trail_after(&self.trail, &place);
        self.place = place;
        self.cursor = cursor;
        self.marked.clear();
    }

    pub fn mark(&mut self, names: impl IntoIterator<Item = EntryName>, mode: MarkMode) {
        if mode == MarkMode::Replace {
            self.marked.clear();
        }
        for name in names {
            let marks = match mode {
                MarkMode::Replace | MarkMode::Add => true,
                MarkMode::Remove => false,
                MarkMode::Toggle => !self.marked.contains(&name),
            };
            if marks {
                self.marked.insert(name);
            } else {
                self.marked.remove(&name);
            }
        }
    }
}

fn push_limited(places: &mut Vec<Place>, place: Place) {
    if places.len() >= HISTORY_LIMIT {
        places.remove(0);
    }
    places.push(place);
}
