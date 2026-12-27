//! Listings: loading what the shown tabs need, typing to filter, sorting and refreshing.

use std::collections::HashSet;
use std::sync::Arc;

use fdash_contracts::ListingTag;
use fdash_domain::{EntryName, RootId, VfsPath};

use super::{App, Side};
use crate::app::replies::Waiting;
use crate::core_call::{CoreCall, CoreFailure};
use crate::folder::{MarkMode, RowName, SortKey};
use crate::folder_view::{FolderView, Listing};
use crate::jobs::error_text;
use crate::listing::{Entry, RowKind};
use crate::place::{Place, parent_of};
use crate::tab::{Tab, TabContent, TabId};

impl App {
    /// Gives every shown tab what it needs: a listing, an order, a text, an image. Forgets what closed tabs had.
    pub(super) fn settle_folders(&mut self) {
        let is_open = |id: &TabId| self.workspace.find(id).is_some();
        self.folders.retain(|id, _| is_open(id));
        self.texts_shown.retain(|id, _| is_open(id));
        self.cancel_closed_viewers();
        let before = Side::BOTH.map(|side| self.on_screen.get(side).clone());
        for side in Side::BOTH {
            let id = self.workspace.panel(side).active().id.clone();
            let came_up = *self.on_screen.get(side) != id;
            self.on_screen.get_mut(side).clone_from(&id);
            if self.workspace.folder(side).is_some() {
                self.settle_folder(side, &id, came_up);
            }
        }
        self.settle_texts(before);
        self.settle_images();
    }

    /// Ends the calls of closed tabs: nobody waits for the answers.
    fn cancel_closed_viewers(&mut self) {
        let open: HashSet<_> = self.workspace.tabs().map(|tab| tab.id.clone()).collect();
        self.cancel_calls(|waiting| {
            matches!(waiting, Waiting::Text(tab, _) | Waiting::Image(tab, _) if !open.contains(tab))
        });
    }

    fn settle_folder(&mut self, side: Side, id: &TabId, came_up: bool) {
        let Some(folder) = self.workspace.folder_mut(side) else {
            return;
        };
        let view = self.folders.get_mut(id);
        match view.filter(|view| view.place == folder.place) {
            Some(view) => {
                if !view.is_shown_as(folder.options) && view.listing == Listing::Ready {
                    view.arrange(folder, &self.names);
                    self.reveal(side);
                }
                if came_up {
                    self.reveal(side);
                    self.load(id);
                }
            }
            None => {
                let before = self.folders.get(id);
                let place = folder.place.clone();
                let view = FolderView::loading(place, before, None);
                self.folders.insert(id.clone(), view);
                self.reveal(side);
                self.load(id);
            }
        }
    }

    /// Lists the folder of a tab, again when it is listed already.
    fn load(&mut self, id: &TabId) {
        let Some(view) = self.folders.get(id).filter(|_| self.is_connected) else {
            return;
        };
        let request = match &view.place {
            None => CoreCall::Roots,
            Some(path) => CoreCall::List {
                path: path.clone(),
                known: view.tag.clone(),
            },
        };
        let call = self.call(request, Waiting::Folder(id.clone()));
        if let Some(view) = self.folders.get_mut(id) {
            view.call = Some(call);
        }
    }

    pub(super) fn refresh_shown(&mut self) {
        for side in Side::BOTH {
            let id = self.on_screen.get(side).clone();
            self.load(&id);
        }
    }

    /// The folder did not change since the listing that is here.
    pub(super) fn is_as_before(&mut self, id: &TabId, call: u64) {
        let view = self.folders.get_mut(id);
        if let Some(view) = view.filter(|view| view.call == Some(call)) {
            view.call = None;
        }
    }

    pub(super) fn listed(
        &mut self,
        id: &TabId,
        call: u64,
        entries: Arc<[Entry]>,
        tag: Option<ListingTag>,
    ) {
        let Some((side, _)) = self.workspace.locate(id) else {
            return;
        };
        let is_awaited = |view: &&mut FolderView| view.call == Some(call);
        let Some(view) = self.folders.get_mut(id).filter(is_awaited) else {
            return;
        };
        let is_shown = self.workspace.panel(side).active().id == *id;
        // A tab changed while it was hidden is arranged when it comes up.
        let Some(folder) = self.workspace.folder_mut(side).filter(|_| is_shown) else {
            view.call = None;
            return;
        };
        if view.place.is_none() {
            self.roots = entries.to_vec();
        }
        let was_loading = view.listing != Listing::Ready;
        view.show(entries, tag, folder, &self.names);
        if was_loading {
            self.reveal(side);
        }
    }

    pub(super) fn not_listed(&mut self, id: &TabId, call: u64, failure: &CoreFailure) {
        let text = error_text(&failure.code, &failure.message, &self.texts);
        if let Some(view) = self
            .folders
            .get_mut(id)
            .filter(|view| view.call == Some(call))
        {
            view.fail(text);
        }
    }

    pub(super) fn view(&self, side: Side) -> Option<&FolderView> {
        self.folders.get(&self.workspace.panel(side).active().id)
    }

    /// Changes the rows' filter of the active tab.
    pub(super) fn filter(&mut self, change: impl FnOnce(String) -> Option<String>) {
        let side = self.workspace.active;
        let id = self.workspace.active_tab().id.clone();
        let (Some(view), Some(folder)) =
            (self.folders.get_mut(&id), self.workspace.folder_mut(side))
        else {
            return;
        };
        if view.listing == Listing::Ready {
            view.filter = change(view.filter.take().unwrap_or_default());
            view.narrow(folder);
            self.reveal(side);
        }
    }

    pub(super) fn sort_by(&mut self, key: SortKey) {
        if let Some(folder) = self.workspace.folder_mut(self.workspace.active) {
            folder.options.sort = folder.options.sort.chosen(key);
            self.defaults.sort = folder.options.sort;
        }
    }

    pub(super) fn toggle_hidden(&mut self) {
        if let Some(folder) = self.workspace.folder_mut(self.workspace.active) {
            folder.options.show_hidden = !folder.options.show_hidden;
            self.defaults.show_hidden = folder.options.show_hidden;
        }
    }

    /// Shows a place in the active tab, or in a new one beside a tab that shall stay.
    pub(super) fn go(&mut self, place: Place, cursor: Option<EntryName>) {
        let cursor = cursor.map(RowName::Entry);
        let tab = self.workspace.active_tab();
        if tab.locked || tab.folder().is_none() {
            let id = self.new_tab_id();
            let tab = Tab::of_folder(id, place, self.defaults, cursor);
            if !self.workspace.open(self.workspace.active, tab, false) {
                self.tell_full(self.workspace.active);
            }
            return;
        }
        self.workspace
            .navigate(|folder| folder.go(place, cursor, false));
    }

    pub(super) fn go_up(&mut self) {
        let place = self
            .workspace
            .folder(self.workspace.active)
            .map(|folder| &folder.place);
        if let Some((parent, left)) = place.and_then(parent_of) {
            self.go(parent, left);
        }
    }

    /// The path of a row of a panel.
    pub(super) fn path_of(&self, side: Side, row: usize) -> Option<VfsPath> {
        let view = self.view(side)?;
        let entry = view.rows().entry_at(row)?;
        match &view.place {
            Some(folder) => Some(folder.child(&entry.name)),
            None => Some(VfsPath::root(RootId::parse(entry.name.as_str()?).ok()?)),
        }
    }

    /// Opens the row of the cursor: a folder in the tab, a file in its viewer.
    pub(super) fn open_row(&mut self, side: Side, row: usize) {
        let Some(view) = self.view(side) else {
            return;
        };
        match view.rows().kind_at(row) {
            Some(RowKind::Parent) => self.go_up(),
            Some(kind) if kind.is_folder() => self.go(self.path_of(side, row), None),
            Some(_) => self.open_file(side, row),
            None => {}
        }
    }

    pub(super) fn open_in_new_tab(&mut self, side: Side, row: usize) {
        let is_folder =
            |view: &FolderView| view.rows().kind_at(row).is_some_and(RowKind::is_folder);
        if self.view(side).is_some_and(is_folder) {
            let id = self.new_tab_id();
            let tab = Tab::of_folder(id, self.path_of(side, row), self.defaults, None);
            if !self.workspace.open(side, tab, true) {
                self.tell_full(side);
            }
        }
    }

    /// Shows a file in the other panel, so that its folder stays in sight.
    fn open_file(&mut self, side: Side, row: usize) {
        if let Some(path) = self.path_of(side, row) {
            self.open_path(side, path);
        }
    }

    pub(super) fn open_path(&mut self, side: Side, path: VfsPath) {
        let opener = self.workspace.panel(side).active().id.clone();
        let shows =
            |tab: &&Tab| matches!(&tab.content, TabContent::File { path: at, .. } if *at == path);
        let shown = self.workspace.tabs().find(shows).map(|tab| tab.id.clone());
        if let Some(id) = shown {
            self.workspace.set_opener(&id, opener);
            self.workspace.activate(&id);
            return;
        }
        let name = path.name().map(ToString::to_string);
        let content = TabContent::File {
            view: self.view_of(&name.unwrap_or_default()),
            path,
            opener: Some(opener),
        };
        let tab = Tab {
            id: self.new_tab_id(),
            locked: false,
            content,
        };
        if self.workspace.open(side.other(), tab, false) {
            self.workspace.active = side.other();
        } else {
            self.tell_full(side.other());
        }
    }

    /// The entries a file command is about: the marked ones, else the one with the cursor.
    pub(super) fn chosen_paths(&self, side: Side) -> Vec<VfsPath> {
        let (Some(view), Some(folder)) = (self.view(side), self.workspace.folder(side)) else {
            return Vec::new();
        };
        let Some(place) = &view.place else {
            return Vec::new();
        };
        let marked = view
            .rows()
            .shown()
            .filter(|entry| folder.marked.contains(&entry.name));
        let marked: Vec<_> = marked.map(|entry| place.child(&entry.name)).collect();
        if !marked.is_empty() {
            return marked;
        }
        let row = view.cursor(folder.cursor.as_ref());
        row.and_then(|row| self.path_of(side, row))
            .into_iter()
            .collect()
    }

    pub(super) fn cursor_row(&self, side: Side) -> Option<usize> {
        self.view(side)?
            .cursor(self.workspace.folder(side)?.cursor.as_ref())
    }

    /// Puts the cursor on a row, kept within the listing.
    pub(super) fn put_cursor(&mut self, side: Side, row: usize) {
        let Some(view) = self.view(side) else {
            return;
        };
        let name = view
            .rows()
            .name_at(row.min(view.rows().len().saturating_sub(1)));
        if name.is_some() {
            self.workspace.set_cursor(side, name);
            self.reveal(side);
        }
    }

    pub(super) fn mark(&mut self, side: Side, names: Vec<EntryName>, mode: MarkMode) {
        let id = &self.workspace.panel(side).active().id;
        if let Some(view) = self.folders.get_mut(id).filter(|view| view.place.is_some())
            && let Some(folder) = self.workspace.folder_mut(side)
        {
            folder.mark(names, mode);
            view.count_marked(folder);
        }
    }
}
