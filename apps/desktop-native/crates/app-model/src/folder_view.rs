//! What a tab knows of the folder it shows: its rows, the filter typed into it and how the listing goes.

use std::cell::Cell;
use std::sync::Arc;

use fdash_contracts::ListingTag;

use crate::folder::{FolderTab, RowName, ViewOptions};
use crate::listing::{Entry, NameOrder};
use crate::place::Place;
use crate::rows::{MarkedTotal, Rows};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Listing {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Debug)]
pub(crate) struct FolderView {
    pub place: Place,
    pub listing: Listing,
    options: ViewOptions,
    entries: Arc<[Entry]>,
    /// Stands for `entries`; without one all of the folder is asked for.
    pub tag: Option<ListingTag>,
    all: Rows,
    shown: Rows,
    pub filter: Option<String>,
    pub marked: MarkedTotal,
    /// The call whose answer it waits for; an older one is late.
    pub call: Option<u64>,
    /// The rows shown before and the row of their cursor, until this folder's are here: no blank in between.
    before: Option<(Rows, Option<usize>)>,
    /// Where the cursor was found last.
    cursor_row: Cell<usize>,
}

impl FolderView {
    pub fn loading(place: Place, before: Option<&Self>, cursor: Option<&RowName>) -> Self {
        let before = before.map(|view| match &view.before {
            Some(before) => before.clone(),
            None => (view.shown.clone(), view.cursor(cursor)),
        });
        Self {
            place,
            listing: Listing::Loading,
            options: ViewOptions::default(),
            entries: Arc::default(),
            tag: None,
            all: Rows::default(),
            shown: Rows::default(),
            filter: None,
            marked: MarkedTotal::default(),
            call: None,
            before,
            cursor_row: Cell::new(0),
        }
    }

    /// The rows the user can act on.
    pub fn rows(&self) -> &Rows {
        &self.shown
    }

    /// All rows, before the filter.
    pub fn all(&self) -> &Rows {
        &self.all
    }

    /// The rows to draw with the place of the cursor.
    pub fn drawn(&self, cursor: Option<&RowName>) -> (&Rows, Option<usize>) {
        match &self.before {
            Some((rows, row)) if self.listing == Listing::Loading => (rows, *row),
            _ => (&self.shown, self.cursor(cursor)),
        }
    }

    /// The row of the cursor. It mostly is where it was, which saves a search through a large folder.
    pub fn cursor(&self, cursor: Option<&RowName>) -> Option<usize> {
        let last = self.cursor_row.get();
        if cursor.is_some() && self.shown.name_at(last).as_ref() == cursor {
            return Some(last);
        }
        let row = self.shown.cursor(cursor)?;
        self.cursor_row.set(row);
        Some(row)
    }

    pub fn is_shown_as(&self, options: ViewOptions) -> bool {
        self.options == options
    }

    pub fn show(
        &mut self,
        entries: Arc<[Entry]>,
        tag: Option<ListingTag>,
        folder: &mut FolderTab,
        names: &NameOrder,
    ) {
        self.entries = entries;
        self.tag = tag;
        self.listing = Listing::Ready;
        self.before = None;
        self.call = None;
        self.arrange(folder, names);
        // What is gone is no longer marked.
        if !folder.marked.is_empty() {
            let present: std::collections::HashSet<_> =
                self.all.shown().map(|entry| entry.name.clone()).collect();
            folder.marked.retain(|name| present.contains(name));
        }
        self.count_marked(folder);
    }

    pub fn fail(&mut self, message: String) {
        self.listing = Listing::Failed(message);
        self.before = None;
        self.call = None;
        self.tag = None;
        self.shown = Rows::default();
    }

    /// Orders the entries as the tab wants them, the cursor staying near its row.
    pub fn arrange(&mut self, folder: &mut FolderTab, names: &NameOrder) {
        self.options = folder.options;
        let entries = Arc::clone(&self.entries);
        self.all = Rows::new(entries, folder.options, folder.place.is_some(), names);
        self.narrow(folder);
    }

    /// Applies the filter. Marked rows it hides lose their mark.
    pub fn narrow(&mut self, folder: &mut FolderTab) {
        let query = self
            .filter
            .as_deref()
            .filter(|query| !query.trim().is_empty());
        let shown = match query {
            Some(query) => self.all.narrowed(query),
            None => self.all.clone(),
        };
        if let Some(cursor) = self.shown.cursor_after(&shown, folder.cursor.as_ref()) {
            folder.cursor = Some(cursor);
        }
        self.shown = shown;
        if query.is_some() {
            if !folder.marked.is_empty() {
                let kept = self
                    .shown
                    .shown()
                    .filter(|entry| folder.marked.contains(&entry.name));
                folder.marked = kept.map(|entry| entry.name.clone()).collect();
            }
            // A typed name is about entries, not about the way up.
            if folder.cursor == Some(RowName::Parent) {
                folder.cursor = None;
            }
        }
        self.count_marked(folder);
    }

    pub fn count_marked(&mut self, folder: &FolderTab) {
        self.marked = self.shown.marked_total(&folder.marked);
    }
}
