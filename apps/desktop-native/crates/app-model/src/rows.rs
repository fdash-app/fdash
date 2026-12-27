//! The rows a panel shows of a listing: hidden entries left out, folders first, sorted, narrowed by a filter, the
//! row to the parent folder on top. Rows are found by position, so drawing asks only for those it shows.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::{Arc, Weak};

use fdash_domain::{EntryName, NameFilter};

use crate::folder::{RowName, SortKey, ViewOptions};
use crate::listing::{Entry, NameOrder, RowKind};

#[derive(Debug, Clone, Default)]
pub struct Rows {
    entries: Arc<[Entry]>,
    /// Places in `entries`, in the order shown.
    order: Arc<[u32]>,
    has_parent: bool,
}

/// How many entries are marked, and their bytes (folders count as none).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MarkedTotal {
    pub count: usize,
    pub bytes: u64,
}

impl Rows {
    /// All rows of a listing; `has_parent` for a folder, not for the roots overview.
    pub fn new(
        entries: Arc<[Entry]>,
        options: ViewOptions,
        has_parent: bool,
        names: &NameOrder,
    ) -> Self {
        let shown = (0u32..)
            .zip(entries.iter())
            .filter(|(_, entry)| options.show_hidden || !entry.is_hidden);
        let order = sorted(shown.collect(), options, names);
        Self {
            entries,
            order,
            has_parent,
        }
    }

    /// The rows a filter keeps; the row to the parent stays.
    pub fn narrowed(&self, query: &str) -> Self {
        let filter = NameFilter::new(query);
        let keeps = |index: &&u32| {
            let entry = self.entry(**index);
            entry.is_some_and(|entry| match &entry.secondary {
                Some(secondary) => filter.matches(&format!("{} {secondary}", entry.text())),
                None => match (&entry.label, entry.name.as_str()) {
                    (None, Some(name)) => filter.matches(name),
                    _ => filter.matches(&entry.text()),
                },
            })
        };
        Self {
            entries: Arc::clone(&self.entries),
            order: self.order.iter().filter(keeps).copied().collect(),
            has_parent: self.has_parent,
        }
    }

    /// Says later whether these are still the rows, without holding them.
    pub fn mark(&self) -> Weak<[u32]> {
        Arc::downgrade(&self.order)
    }

    pub fn is_marked_by(&self, mark: &Weak<[u32]>) -> bool {
        std::ptr::addr_eq(mark.as_ptr(), Arc::as_ptr(&self.order))
    }

    fn entry(&self, index: u32) -> Option<&Entry> {
        self.entries.get(usize::try_from(index).ok()?)
    }

    pub fn len(&self) -> usize {
        self.order.len() + usize::from(self.has_parent)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The entries shown, without the row to the parent.
    pub fn entry_count(&self) -> usize {
        self.order.len()
    }

    /// The entry of a row; `None` for the row to the parent and past the end.
    pub fn entry_at(&self, row: usize) -> Option<&Entry> {
        let place = row.checked_sub(usize::from(self.has_parent))?;
        self.entry(*self.order.get(place)?)
    }

    pub fn is_parent(&self, row: usize) -> bool {
        self.has_parent && row == 0
    }

    pub fn kind_at(&self, row: usize) -> Option<RowKind> {
        if self.is_parent(row) {
            return Some(RowKind::Parent);
        }
        Some(self.entry_at(row)?.kind)
    }

    pub fn name_at(&self, row: usize) -> Option<RowName> {
        if self.is_parent(row) {
            return Some(RowName::Parent);
        }
        Some(RowName::Entry(self.entry_at(row)?.name.clone()))
    }

    pub fn shown(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.order.iter().filter_map(|index| self.entry(*index))
    }

    pub fn position(&self, name: &RowName) -> Option<usize> {
        match name {
            RowName::Parent => self.has_parent.then_some(0),
            RowName::Entry(name) => {
                let place = self.shown().position(|entry| entry.name == *name)?;
                Some(place + usize::from(self.has_parent))
            }
        }
    }

    /// The row the cursor is on: the one it names, else the first entry; `None` without rows.
    pub fn cursor(&self, cursor: Option<&RowName>) -> Option<usize> {
        let first = usize::from(self.has_parent && self.len() > 1);
        let named = cursor.and_then(|name| self.position(name));
        named.or_else(|| (!self.is_empty()).then_some(first))
    }

    /// The names from one row to another, in the order shown, without the row to the parent.
    pub fn names_between(&self, from: usize, to: usize) -> Vec<EntryName> {
        let rows = from.min(to)..=from.max(to);
        let entries = rows.filter_map(|row| self.entry_at(row));
        entries.map(|entry| entry.name.clone()).collect()
    }

    pub fn marked_total(&self, marked: &HashSet<EntryName>) -> MarkedTotal {
        if marked.is_empty() {
            return MarkedTotal::default();
        }
        let entries = self.shown().filter(|entry| marked.contains(&entry.name));
        entries.fold(MarkedTotal::default(), |total, entry| MarkedTotal {
            count: total.count + 1,
            bytes: match entry.kind {
                RowKind::File => total.bytes.saturating_add(entry.size.unwrap_or_default()),
                _ => total.bytes,
            },
        })
    }

    /// Where the cursor goes when these rows became `after` and its row is gone: the nearest one below that is still
    /// there, else the nearest above. `None` when it stays.
    pub fn cursor_after(&self, after: &Self, cursor: Option<&RowName>) -> Option<RowName> {
        let cursor = cursor?;
        if after.position(cursor).is_some() {
            return None;
        }
        let from = self.position(cursor)?;
        let present: HashSet<&EntryName> = after.shown().map(|entry| &entry.name).collect();
        let survives = |row: &usize| match self.entry_at(*row) {
            Some(entry) => present.contains(&entry.name),
            None => after.has_parent,
        };
        let below = (from + 1..self.len()).find(survives);
        let nearest = below.or_else(|| (0..from).rev().find(survives))?;
        self.name_at(nearest)
    }
}

fn sorted(mut shown: Vec<(u32, &Entry)>, options: ViewOptions, names: &NameOrder) -> Arc<[u32]> {
    let descending = options.sort.descending;
    let directed = |order: Ordering| if descending { order.reverse() } else { order };
    let by_name = |a: &Entry, b: &Entry| {
        let keys = a.sort_key().cmp(b.sort_key());
        keys.then_with(|| a.name.cmp(&b.name))
    };
    let folders = |a: &Entry, b: &Entry| b.kind.is_folder().cmp(&a.kind.is_folder());
    let mut sort_by = |key: &dyn Fn(&Entry, &Entry) -> Ordering| {
        shown.sort_unstable_by(|(_, a), (_, b)| {
            folders(a, b).then_with(|| directed(key(a, b).then_with(|| by_name(a, b))))
        });
    };
    match options.sort.key {
        SortKey::Name => sort_by(&|_, _| Ordering::Equal),
        SortKey::Size => sort_by(&|a, b| a.size.cmp(&b.size)),
        SortKey::Mtime => sort_by(&|a, b| a.mtime_ms.cmp(&b.mtime_ms)),
        SortKey::Ext => {
            // Each extension's key once, not twice per comparison.
            let mut keyed: Vec<_> = shown
                .into_iter()
                .map(|(index, entry)| (names.key(&entry.extension()), index, entry))
                .collect();
            keyed.sort_unstable_by(|(ext_a, _, a), (ext_b, _, b)| {
                let by_ext = ext_a.cmp(ext_b).then_with(|| by_name(a, b));
                folders(a, b).then_with(|| directed(by_ext))
            });
            return keyed.into_iter().map(|(_, index, _)| index).collect();
        }
    }
    shown.into_iter().map(|(index, _)| index).collect()
}
