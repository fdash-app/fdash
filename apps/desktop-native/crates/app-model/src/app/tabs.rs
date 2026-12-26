//! Opening, closing and moving tabs.

use super::{App, MessageTone};
use crate::app::pointer::PointerButton;
use crate::panel::MAX_TABS_PER_PANEL;
use crate::place::Place;
use crate::tab::{Tab, TabId};
use crate::workspace::Side;

impl App {
    pub(super) fn new_tab_id(&mut self) -> TabId {
        loop {
            let id = format!("t{}", self.next_id());
            if self.workspace.find(&id).is_none() {
                return id;
            }
        }
    }

    pub(super) fn focus(&mut self, side: Side) {
        if self.workspace.active != side {
            self.workspace.active = side;
            self.path_edit = None;
        }
    }

    fn side_name(&self, side: Side) -> String {
        self.texts.get(match side {
            Side::Left => "tabMenu.leftPanel",
            Side::Right => "tabMenu.rightPanel",
        })
    }

    pub(super) fn tell_full(&mut self, side: Side) {
        let max = MAX_TABS_PER_PANEL.to_string();
        let panel = self.side_name(side);
        let text = self
            .texts
            .fill("tabMenu.full", &[("panel", &panel), ("max", &max)]);
        self.tell(text, MessageTone::Error);
    }

    fn tab_of(&mut self, place: Place) -> Tab {
        let id = self.new_tab_id();
        Tab::of_folder(id, place, self.defaults, None)
    }

    /// A new tab in the home folder, else beside its neighbour in the same place.
    pub(super) fn new_tab(&mut self, side: Side) {
        let place = self
            .home
            .clone()
            .or_else(|| self.workspace.panel(side).active().place());
        let tab = self.tab_of(place);
        if self.workspace.open(side, tab, false) {
            self.focus(side);
        } else {
            self.tell_full(side);
        }
    }

    pub(super) fn close_tab(&mut self, id: &str) {
        let replacement = self.tab_of(self.home.clone());
        self.workspace.close(id, Some(replacement));
    }

    /// Leaves a text for the list; a locked one is not closed.
    pub(super) fn close_viewer(&mut self, id: &str) {
        if self.workspace.find(id).is_some_and(|tab| tab.locked) {
            self.go_back_from(id);
        } else {
            self.close_tab(id);
        }
    }

    /// Goes from a text to the tab it was opened from, else to its neighbour, else to a new one. It stays open.
    pub(super) fn go_back_from(&mut self, id: &str) {
        let Some((side, index)) = self.workspace.locate(id) else {
            return;
        };
        let opener = self.workspace.find(id).and_then(Tab::opener);
        let opener = opener.filter(|opener| self.workspace.find(opener).is_some());
        let tabs = self.workspace.panel(side).tabs();
        let neighbour = tabs
            .get(index + 1)
            .or_else(|| tabs.get(index.checked_sub(1)?));
        match opener.or_else(|| neighbour.map(|tab| &tab.id)).cloned() {
            Some(next) => self.workspace.activate(&next),
            None => self.new_tab(side),
        }
    }

    pub(super) fn close_all(&mut self, side: Side) {
        let tabs = self.workspace.panel(side).tabs();
        let ids: Vec<_> = tabs.iter().map(|tab| tab.id.clone()).collect();
        for id in ids {
            self.close_tab(&id);
        }
    }

    pub(super) fn tab_pressed(&mut self, id: &str, button: PointerButton) {
        let Some((side, _)) = self.workspace.locate(id) else {
            return;
        };
        match button {
            PointerButton::Primary => {
                self.focus(side);
                self.workspace.activate(id);
            }
            PointerButton::Secondary => self.open_tab_menu(id),
            PointerButton::Middle => self.close_tab(id),
        }
    }

    /// Shows the tab `step` places further, around the ends.
    pub(super) fn cycle_tab(&mut self, step: isize) {
        let panel = self.workspace.panel(self.workspace.active);
        let count = panel.tabs().len();
        let forward = step.rem_euclid(count.cast_signed()).unsigned_abs();
        self.show_tab((panel.active_index() + forward) % count);
    }

    pub(super) fn show_tab(&mut self, index: usize) {
        let tab = self
            .workspace
            .panel(self.workspace.active)
            .tabs()
            .get(index);
        if let Some(id) = tab.map(|tab| tab.id.clone()) {
            self.workspace.activate(&id);
        }
    }

    pub(super) fn shift_tab(&mut self, id: &str, forward: bool) {
        if let Some((side, index)) = self.workspace.locate(id) {
            // Before the tab after the next one, or before the previous one.
            let to = if forward {
                index + 2
            } else {
                index.saturating_sub(1)
            };
            self.workspace.move_to(id, side, to, None);
        }
    }

    pub(super) fn move_tab_to_other(&mut self, id: &str) {
        if let Some((side, _)) = self.workspace.locate(id) {
            let end = self.workspace.panel(side.other()).tabs().len();
            let replacement = self.tab_of(self.home.clone());
            if !self
                .workspace
                .move_to(id, side.other(), end, Some(replacement))
            {
                self.tell_full(side.other());
            }
        }
    }

    pub(super) fn copy_tab_to_other(&mut self, id: &str) {
        let Some((side, _)) = self.workspace.locate(id) else {
            return;
        };
        let place = self.workspace.find(id).and_then(Tab::place);
        let tab = self.tab_of(place);
        if !self.workspace.open(side.other(), tab, false) {
            self.tell_full(side.other());
        }
    }

    pub(super) fn duplicate_tab(&mut self, id: &str) {
        let copy = self.new_tab_id();
        if !self.workspace.duplicate(id, copy)
            && let Some((side, _)) = self.workspace.locate(id)
        {
            self.tell_full(side);
        }
    }

    pub(super) fn set_home(&mut self, id: &str) {
        self.home = self.workspace.find(id).and_then(Tab::place);
        self.tell(self.texts.get("tabMenu.homeSet"), MessageTone::Info);
    }
}
