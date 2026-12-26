//! One panel's tabs. A panel always has a tab, and the active one is one of them.

use crate::tab::{Tab, TabId};

pub const MAX_TABS_PER_PANEL: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    tabs: Vec<Tab>,
    active: usize,
    /// Tabs shown before the active one, the last shown first.
    shown_before: Vec<TabId>,
}

impl Panel {
    pub fn new(tab: Tab) -> Self {
        Self {
            tabs: vec![tab],
            active: 0,
            shown_before: Vec::new(),
        }
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub(crate) fn tabs_mut(&mut self) -> &mut [Tab] {
        &mut self.tabs
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "`active` is a place in `tabs`, which are never empty"
    )]
    pub fn active(&self) -> &Tab {
        &self.tabs[self.active]
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "`active` is a place in `tabs`, which are never empty"
    )]
    pub(crate) fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn is_full(&self) -> bool {
        self.tabs.len() >= MAX_TABS_PER_PANEL
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    pub(crate) fn show(&mut self, index: usize) {
        if index != self.active && index < self.tabs.len() {
            let left = self.active().id.clone();
            self.active = index;
            self.shown_before.retain(|id| *id != left);
            self.shown_before.insert(0, left);
            self.forget_gone();
        }
    }

    fn forget_gone(&mut self) {
        let active = &self.active().id;
        let is_behind = |id: &TabId| id != active && self.position(id).is_some();
        let kept = self.shown_before.iter().filter(|id| is_behind(id));
        self.shown_before = kept.cloned().collect();
    }

    pub(crate) fn insert(&mut self, index: usize, tab: Tab, show: bool) {
        let index = index.min(self.tabs.len());
        self.tabs.insert(index, tab);
        if index <= self.active {
            self.active += 1;
        }
        if show {
            self.show(index);
        }
    }

    /// Takes a tab out; the last one only for `replacement`.
    pub(crate) fn take(&mut self, index: usize, replacement: Option<Tab>) -> Option<Tab> {
        if index >= self.tabs.len() {
            return None;
        }
        if self.tabs.len() == 1 {
            let fresh = Self::new(replacement?);
            return std::mem::replace(self, fresh).tabs.pop();
        }
        let next = if index == self.active {
            self.successor(index)?
        } else {
            self.active().id.clone()
        };
        let gone = self.tabs.remove(index);
        self.active = self.position(&next).unwrap_or_default();
        self.forget_gone();
        Some(gone)
    }

    /// The tab shown once the one at `index` is gone: for a tab opened from another one that tab, else the one
    /// it covered; for a folder the one to its right, else the last.
    fn successor(&self, index: usize) -> Option<TabId> {
        let gone = self.tabs.get(index)?;
        let opener = gone.opener().filter(|id| self.position(id).is_some());
        let covered = self.shown_before.iter().find(|id| **id != gone.id);
        let left = index.checked_sub(1).and_then(|left| self.tabs.get(left));
        let beside = self.tabs.get(index + 1).or(left).map(|tab| &tab.id);
        let opened_from = opener.or(covered.filter(|_| gone.folder().is_none()));
        opened_from.or(beside).cloned()
    }

    /// Closes every other unlocked tab.
    pub(crate) fn keep_only(&mut self, id: &str) {
        self.tabs.retain(|tab| tab.id == id || tab.locked);
        self.active = self.position(id).unwrap_or_default();
        self.forget_gone();
    }

    /// Moves the tab at `from` before the one now at `to`, and shows it.
    pub(crate) fn reorder(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() {
            return;
        }
        self.show(from);
        let tab = self.tabs.remove(from);
        let target = if to > from { to - 1 } else { to }.min(self.tabs.len());
        self.tabs.insert(target, tab);
        self.active = target;
    }
}
