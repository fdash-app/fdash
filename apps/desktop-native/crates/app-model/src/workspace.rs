//! The two panels with their tabs. A tab's id is there once; what would break the panels changes nothing.

use fdash_domain::VfsPath;
use fdash_json::Json;

use crate::folder::{FolderTab, RowName};
use crate::panel::Panel;
use crate::tab::{FileView, Tab, TabContent, TabId};

/// Left or right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    pub const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    panels: [Panel; 2],
    pub active: Side,
}

impl Workspace {
    pub fn new(left: Panel, right: Panel) -> Self {
        Self {
            panels: [left, right],
            active: Side::Left,
        }
    }

    pub fn panel(&self, side: Side) -> &Panel {
        let [left, right] = &self.panels;
        match side {
            Side::Left => left,
            Side::Right => right,
        }
    }

    fn panel_mut(&mut self, side: Side) -> &mut Panel {
        let [left, right] = &mut self.panels;
        match side {
            Side::Left => left,
            Side::Right => right,
        }
    }

    pub fn active_tab(&self) -> &Tab {
        self.panel(self.active).active()
    }

    pub fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.panels.iter().flat_map(Panel::tabs)
    }

    pub fn find(&self, id: &str) -> Option<&Tab> {
        self.tabs().find(|tab| tab.id == id)
    }

    pub fn locate(&self, id: &str) -> Option<(Side, usize)> {
        let at = |side: Side| Some((side, self.panel(side).position(id)?));
        at(Side::Left).or_else(|| at(Side::Right))
    }

    /// The folder the active tab of a panel shows.
    pub fn folder(&self, side: Side) -> Option<&FolderTab> {
        self.panel(side).active().folder()
    }

    pub fn folder_mut(&mut self, side: Side) -> Option<&mut FolderTab> {
        self.panel_mut(side).active_mut().folder_mut()
    }

    /// Opens a tab at the end of a panel; a background tab leaves everything shown as it is.
    pub fn open(&mut self, side: Side, tab: Tab, background: bool) -> bool {
        let end = self.panel(side).tabs().len();
        self.open_at(side, end, tab, background)
    }

    fn open_at(&mut self, side: Side, index: usize, tab: Tab, background: bool) -> bool {
        if self.locate(&tab.id).is_some() || self.panel(side).is_full() {
            return false;
        }
        self.panel_mut(side).insert(index, tab, !background);
        if !background {
            self.active = side;
        }
        true
    }

    /// Closes an unlocked tab; the last one of a panel only for `replacement`. The tab it was opened from is
    /// shown then, also in the other panel, when the user was in the closed one.
    pub fn close(&mut self, id: &str, replacement: Option<Tab>) -> bool {
        let Some((side, index)) = self.locate(id) else {
            return false;
        };
        let panel = self.panel(side);
        let was_here = self.active == side && panel.active_index() == index;
        if panel.tabs().get(index).is_none_or(|tab| tab.locked) {
            return false;
        }
        let replacement = replacement.filter(|tab| self.locate(&tab.id).is_none());
        let Some(gone) = self.panel_mut(side).take(index, replacement) else {
            return false;
        };
        if let Some(opener) = gone.opener().filter(|_| was_here) {
            self.activate(opener);
        }
        true
    }

    /// Closes every other unlocked tab of the panel that holds `id`, which is shown then.
    pub fn close_others(&mut self, id: &str) {
        if let Some((side, _)) = self.locate(id) {
            self.activate(id);
            self.panel_mut(side).keep_only(id);
        }
    }

    /// Opens a copy right after a tab, without its lock.
    pub fn duplicate(&mut self, id: &str, copy_id: TabId) -> bool {
        let (Some((side, index)), Some(tab)) = (self.locate(id), self.find(id)) else {
            return false;
        };
        let copy = Tab {
            id: copy_id,
            locked: false,
            content: tab.copy(),
        };
        self.open_at(side, index + 1, copy, false)
    }

    /// Moves a tab before the tab now at `index` of a panel. `replacement` is what a panel left empty gets.
    pub fn move_to(&mut self, id: &str, to: Side, index: usize, replacement: Option<Tab>) -> bool {
        let Some((from, at)) = self.locate(id) else {
            return false;
        };
        if from == to {
            self.panel_mut(from).reorder(at, index);
            self.active = to;
            return true;
        }
        if self.panel(to).is_full() {
            return false;
        }
        let replacement = replacement.filter(|tab| self.locate(&tab.id).is_none());
        let Some(tab) = self.panel_mut(from).take(at, replacement) else {
            return false;
        };
        self.panel_mut(to).insert(index, tab, true);
        self.active = to;
        true
    }

    pub fn activate(&mut self, id: &str) {
        if let Some((side, index)) = self.locate(id) {
            self.panel_mut(side).show(index);
            self.active = side;
        }
    }

    fn tab_mut(&mut self, id: &str) -> Option<&mut Tab> {
        let (side, _) = self.locate(id)?;
        let mut tabs = self.panel_mut(side).tabs_mut().iter_mut();
        tabs.find(|tab| tab.id == id)
    }

    /// The folder a tab shows, also one that is out of sight.
    pub fn folder_of(&mut self, id: &str) -> Option<&mut FolderTab> {
        self.tab_mut(id)?.folder_mut()
    }

    /// The tab a file is left for.
    pub fn set_opener(&mut self, id: &str, by: TabId) {
        if let Some(TabContent::File { opener, .. }) = self.tab_mut(id).map(|tab| &mut tab.content)
        {
            *opener = Some(by);
        }
    }

    /// What a viewer shows now: the file, and where in it the user is.
    pub fn keep_view(&mut self, id: &str, file: VfsPath, now: FileView) {
        if let Some(TabContent::File { path, view, .. }) =
            self.tab_mut(id).map(|tab| &mut tab.content)
        {
            *path = file;
            *view = now;
        }
    }

    /// Keeps where the text of a tab was left.
    pub fn keep_text_place(&mut self, id: &str, now: u64) {
        if let Some(TabContent::File {
            view: FileView::Text { place },
            ..
        }) = self.tab_mut(id).map(|tab| &mut tab.content)
        {
            *place = now;
        }
    }

    /// Keeps what a page of a plugin's own saved.
    pub fn keep_page_state(&mut self, id: &str, saved: Option<Json>) {
        if let Some(TabContent::Page(page)) = self.tab_mut(id).map(|tab| &mut tab.content) {
            if saved.is_some() {
                page.files = None;
            }
            page.state = saved;
        }
    }

    pub fn set_locked(&mut self, id: &str, locked: bool) {
        if let Some(tab) = self.tab_mut(id) {
            tab.locked = locked;
        }
    }

    pub fn swap(&mut self) {
        self.panels.reverse();
    }

    /// Changes where the active tab is; a locked tab keeps its folder.
    pub fn navigate(&mut self, change: impl FnOnce(&mut FolderTab)) {
        if !self.active_tab().locked
            && let Some(folder) = self.folder_mut(self.active)
        {
            change(folder);
        }
    }

    pub fn set_cursor(&mut self, side: Side, cursor: Option<RowName>) {
        if let Some(folder) = self.folder_mut(side) {
            folder.cursor = cursor;
        }
    }
}
