//! Menus as data: the commands of a kind that make sense now, and the row the keys are on.

use super::{App, ScreenAct};
use crate::catalogue::MenuKind;
use crate::chord::KeyPress;
use crate::folder::SortKey;
use crate::tab::TabId;
use crate::workspace::Side;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MenuItem {
    Command(String),
    Screen {
        text: String,
        is_enabled: bool,
        is_checked: Option<bool>,
        act: ScreenAct,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenMenu {
    pub kind: MenuKind,
    /// The panel it belongs to.
    pub side: Side,
    /// The tab it is about; else the active one.
    pub(crate) tab: Option<TabId>,
    pub(crate) items: Vec<MenuItem>,
    pub(crate) focused: Option<usize>,
}

impl App {
    fn open_menu(&mut self, kind: MenuKind, side: Side, tab: Option<TabId>) {
        let mut items = self.catalogue.menu(kind).to_vec();
        if kind == MenuKind::App {
            // Without the pages of the web app the menu holds the switches that have no other place.
            items.insert(0, "view.toggleHidden".to_owned());
            items.insert(1, "jobs.toggle".to_owned());
            items.splice(2..2, self.page_commands());
        }
        let items = items.into_iter().map(MenuItem::Command).collect();
        self.show_menu(kind, side, tab, items);
    }

    pub(super) fn show_menu(
        &mut self,
        kind: MenuKind,
        side: Side,
        tab: Option<TabId>,
        items: Vec<MenuItem>,
    ) {
        let is_enabled = |item: &MenuItem| self.is_item_enabled(item, tab.as_deref());
        let checked = |item: &MenuItem| {
            matches!(
                item,
                MenuItem::Screen {
                    is_checked: Some(true),
                    ..
                }
            )
        };
        let focused = items.iter().position(checked);
        let focused = focused.or_else(|| items.iter().position(is_enabled));
        self.menu = focused.map(|focused| OpenMenu {
            kind,
            side,
            tab,
            items,
            focused: Some(focused),
        });
    }

    fn is_item_enabled(&self, item: &MenuItem, tab: Option<&str>) -> bool {
        match item {
            MenuItem::Command(command) => self.is_enabled_for(command, tab),
            MenuItem::Screen { is_enabled, .. } => *is_enabled,
        }
    }

    /// The next row a key can go to, around the ends; rows that do nothing now are passed over.
    fn menu_row(&self, from: usize, forward: bool) -> Option<usize> {
        let menu = self.menu.as_ref()?;
        let count = menu.items.len();
        let step = if forward { 1 } else { count.saturating_sub(1) };
        let rows = (1..=count).map(|times| (from + times * step) % count);
        let mut rows = rows.filter_map(|row| Some((row, menu.items.get(row)?)));
        let found = rows.find(|(_, item)| self.is_item_enabled(item, menu.tab.as_deref()));
        found.map(|(row, _)| row)
    }

    pub(super) fn open_file_menu(&mut self) {
        self.open_menu(MenuKind::File, self.workspace.active, None);
    }

    pub(super) fn open_sort_menu(&mut self) {
        self.open_menu(MenuKind::Sort, self.workspace.active, None);
    }

    pub(super) fn open_tab_menu(&mut self, tab: &str) {
        if let Some((side, _)) = self.workspace.locate(tab) {
            self.open_menu(MenuKind::Tab, side, Some(tab.to_owned()));
        }
    }

    pub(super) fn open_path_menu(&mut self, side: Side) {
        self.focus(side);
        self.open_menu(MenuKind::Path, side, None);
    }

    pub(super) fn open_app_menu(&mut self) {
        self.open_menu(MenuKind::App, Side::Left, None);
    }

    pub(super) fn menu_key(&mut self, press: &KeyPress) {
        let Some(menu) = &self.menu else {
            return;
        };
        let last = menu.items.len().saturating_sub(1);
        let at = menu.focused;
        let next = match press.chord().as_deref() {
            Some("ArrowDown") => self.menu_row(at.unwrap_or(last), true),
            Some("ArrowUp") => self.menu_row(at.unwrap_or(0), false),
            Some("Home") => self.menu_row(last, true),
            Some("End") => self.menu_row(0, false),
            _ => None,
        };
        if let Some(menu) = &mut self.menu {
            menu.focused = next.or(at);
        }
        match press.chord().as_deref() {
            Some("Escape" | "Tab") => self.menu = None,
            Some("Enter" | "NumpadEnter" | "Space") => {
                if let Some(at) = at {
                    self.menu_pressed(at);
                }
            }
            _ => {}
        }
    }

    pub(super) fn menu_pressed(&mut self, index: usize) {
        let Some(menu) = self.menu.clone() else {
            return;
        };
        let is_enabled = |item: &&MenuItem| self.is_item_enabled(item, menu.tab.as_deref());
        let Some(item) = menu.items.get(index).filter(is_enabled) else {
            return;
        };
        self.menu = None;
        match (item, &menu.tab) {
            (MenuItem::Screen { act, .. }, _) => self.act_on_screen(menu.side, act.clone()),
            (MenuItem::Command(command), Some(tab)) => self.run_tab(command, tab),
            (MenuItem::Command(command), None) => self.run(command),
        }
    }

    /// Whether a menu row is a switch that is on now.
    pub(crate) fn is_checked(&self, command: &str) -> Option<bool> {
        let folder = self.workspace.folder(self.workspace.active)?;
        if command == "view.toggleHidden" {
            return Some(folder.options.show_hidden);
        }
        let key = command.strip_prefix("view.sortBy.")?;
        Some(SortKey::from_text(key) == Some(folder.options.sort.key))
    }
}
