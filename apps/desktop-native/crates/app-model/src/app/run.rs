//! What each command does, and when it can.

use fdash_contracts::TransferPlanRequestKind;

use super::App;
use super::page_commands::PLUGIN_COMMAND;
use crate::dialog::{CONFIRM, Dialog, Purpose, Tone};
use crate::folder::{MarkMode, SortKey};
use crate::folder_view::Listing;
use crate::listing::RowKind;
use crate::place::place_text;
use crate::workspace::Side;

impl App {
    /// Whether a command does something now. Commands of the web app that this app does not have never do.
    pub fn is_enabled(&self, command: &str) -> bool {
        self.is_enabled_for(command, None)
    }

    pub(crate) fn is_enabled_for(&self, command: &str, tab: Option<&str>) -> bool {
        let side = self.workspace.active;
        let active = self.workspace.active_tab();
        let tab = tab.and_then(|id| self.workspace.find(id)).unwrap_or(active);
        let folder = active.folder();
        let is_ready = self
            .view(side)
            .is_some_and(|view| view.listing == Listing::Ready);
        let is_in_folder = is_ready && folder.is_some_and(|folder| folder.place.is_some());
        let kind = || self.view(side)?.rows().kind_at(self.cursor_row(side)?);
        let has_entries = || {
            is_in_folder
                && (folder.is_some_and(|folder| !folder.marked.is_empty())
                    || kind().is_some_and(|kind| kind != RowKind::Parent))
        };
        let marked = folder.map_or(0, |folder| folder.marked.len());
        let tabs = |side: Side| self.workspace.panel(side).tabs().len();
        match command {
            "panel.focusOther" | "panel.swap" | "tab.new" | "jobs.toggle" | "app.about"
            | "root.chooseLeft" | "root.chooseRight" | "path.edit" => true,
            "path.copy" | "navigate.home" | "tab.previous" | "tab.next" | "tab.toggleLock"
            | "tab.duplicate" | "tab.copyToOther" | "tab.moveToOther" | "tab.setHome" => true,
            "cursor.up" | "cursor.down" | "cursor.pageUp" | "cursor.pageDown" | "cursor.first"
            | "cursor.last" => is_ready,
            "entry.open" => is_ready && kind().is_some(),
            "entry.view" => is_in_folder && kind().is_some_and(|kind| kind == RowKind::File),
            "entry.openInNewTab" => is_ready && kind().is_some_and(RowKind::is_folder),
            "entry.contextMenu" | "view.sortMenu" => is_ready,
            "navigate.parent" => folder.is_some_and(|folder| folder.place.is_some()),
            "navigate.back" => folder.is_none_or(|folder| !folder.back.is_empty()),
            "navigate.forward" => folder.is_some_and(|folder| !folder.forward.is_empty()),
            "selection.toggleAndDown"
            | "selection.extendUp"
            | "selection.extendDown"
            | "selection.all"
            | "selection.invert" => is_in_folder,
            "selection.clear" => folder.is_some_and(|folder| !folder.marked.is_empty()),
            "tab.close" => !tab.locked,
            "viewer.close" | "viewer.back" => active.is_file(),
            "page.back" => active.folder().is_none() && !active.is_file(),
            "tab.closeOthers" | "tab.closeAll" => tabs(side) > 1 || tabs(side.other()) > 1,
            "tab.moveLeft" => self.workspace.locate(&tab.id).is_some_and(|(_, at)| at > 0),
            "tab.moveRight" => {
                let at = self.workspace.locate(&tab.id);
                at.is_some_and(|(side, at)| at + 1 < tabs(side))
            }
            "view.refresh" | "view.toggleHidden" | "view.sortBy.name" | "view.sortBy.ext"
            | "view.sortBy.size" | "view.sortBy.mtime" => folder.is_some(),
            "entry.copy" | "entry.move" | "entry.delete" => has_entries(),
            "entry.rename" => {
                is_in_folder && marked <= 1 && kind().is_some_and(|kind| kind != RowKind::Parent)
            }
            "folder.create" => is_in_folder,
            "filter.close" => self.view(side).is_some_and(|view| view.filter.is_some()),
            "job.answer" => !self.jobs.asking().is_empty(),
            "status.dismissMessage" => self.message.is_some(),
            _ if command.starts_with(PLUGIN_COMMAND) => active.place().is_some(),
            _ => command
                .strip_prefix("tab.goto")
                .and_then(|number| number.parse::<usize>().ok())
                .is_some_and(|number| number <= tabs(side)),
        }
    }

    pub(super) fn run(&mut self, command: &str) {
        if !self.is_enabled(command) {
            return;
        }
        if !command.starts_with("selection.extend") {
            self.range_start = None;
        }
        let side = self.workspace.active;
        let page = self
            .visible_rows
            .get(side)
            .saturating_sub(1)
            .max(1)
            .cast_signed();
        match command {
            "panel.focusOther" => self.focus(side.other()),
            "panel.swap" => self.workspace.swap(),
            "root.chooseLeft" => self.choose_root(Side::Left),
            "root.chooseRight" => self.choose_root(Side::Right),
            "path.edit" => {
                self.path_edit = Some(place_text(&self.workspace.active_tab().place()));
            }
            "path.copy" => self.copy_path(side),
            "navigate.parent" => self.go_up(),
            "navigate.back" => self.go_back(),
            "navigate.forward" => self
                .workspace
                .navigate(crate::folder::FolderTab::go_forward),
            "navigate.home" => self.go(self.home.clone(), None),
            "cursor.up" => self.step(-1),
            "cursor.down" => self.step(1),
            "cursor.pageUp" => self.step(-page),
            "cursor.pageDown" => self.step(page),
            "cursor.first" => self.step(isize::MIN / 2),
            "cursor.last" => self.step(isize::MAX / 2),
            "selection.toggleAndDown" => {
                if let Some(row) = self.cursor_row(side) {
                    self.toggle_mark(side, row);
                    self.step(1);
                }
            }
            "selection.extendUp" => self.extend(-1),
            "selection.extendDown" => self.extend(1),
            "selection.all" => self.mark(side, self.names(side), MarkMode::Replace),
            "selection.invert" => self.mark(side, self.names(side), MarkMode::Toggle),
            "selection.clear" => self.mark(side, Vec::new(), MarkMode::Replace),
            "entry.open" | "entry.view" => {
                if let Some(row) = self.cursor_row(side) {
                    self.open_row(side, row);
                }
            }
            "entry.openInNewTab" => {
                if let Some(row) = self.cursor_row(side) {
                    self.open_in_new_tab(side, row);
                }
            }
            "entry.contextMenu" => self.open_file_menu(),
            "view.sortMenu" => self.open_sort_menu(),
            "view.refresh" => self.refresh_shown(),
            "view.toggleHidden" => self.toggle_hidden(),
            "entry.copy" => self.ask_transfer(TransferPlanRequestKind::Copy),
            "entry.move" => self.ask_transfer(TransferPlanRequestKind::Move),
            "entry.rename" => self.ask_rename(),
            "entry.delete" => self.ask_delete(),
            "folder.create" => self.ask_new_folder(),
            "filter.close" => self.filter(|_| None),
            "jobs.toggle" => self.are_jobs_open = !self.are_jobs_open,
            "job.answer" => {
                let first = self.jobs.asking().first().map(|job| job.id.clone());
                if let Some(job) = first {
                    self.ask(&job);
                }
            }
            "status.dismissMessage" => self.message = None,
            "app.about" => self.show_about(),
            "tab.new" => self.new_tab(side),
            "tab.previous" => self.cycle_tab(-1),
            "tab.next" => self.cycle_tab(1),
            _ => {
                if let Some(key) = command
                    .strip_prefix("view.sortBy.")
                    .and_then(SortKey::from_text)
                {
                    self.sort_by(key);
                } else if let Some(id) = command.strip_prefix(PLUGIN_COMMAND) {
                    self.run_plugin_command(id);
                } else if let Some(number) = command.strip_prefix("tab.goto") {
                    self.show_tab(number.parse().unwrap_or(1_usize).saturating_sub(1));
                } else {
                    let tab = self.workspace.active_tab().id.clone();
                    self.run_tab(command, &tab);
                }
            }
        }
    }

    pub(super) fn run_tab(&mut self, command: &str, tab: &str) {
        let Some((side, _)) = self.workspace.locate(tab) else {
            return;
        };
        match command {
            "tab.close" => self.close_tab(tab),
            "viewer.close" => self.close_viewer(tab),
            "viewer.back" | "page.back" => self.go_back_from(tab),
            "tab.closeOthers" => self.workspace.close_others(tab),
            "tab.closeAll" => {
                self.close_all(side.other());
                self.close_all(side);
            }
            "tab.copyToOther" => self.copy_tab_to_other(tab),
            "tab.moveToOther" => self.move_tab_to_other(tab),
            "tab.moveLeft" => self.shift_tab(tab, false),
            "tab.moveRight" => self.shift_tab(tab, true),
            "tab.duplicate" => self.duplicate_tab(tab),
            "tab.toggleLock" => {
                let locked = self.workspace.find(tab).is_some_and(|tab| tab.locked);
                self.workspace.set_locked(tab, !locked);
            }
            "tab.setHome" => self.set_home(tab),
            _ => {}
        }
    }

    fn names(&self, side: Side) -> Vec<fdash_domain::EntryName> {
        let view = self.view(side).into_iter();
        view.flat_map(|view| view.rows().shown().map(|entry| entry.name.clone()))
            .collect()
    }

    fn step(&mut self, by: isize) {
        let side = self.workspace.active;
        if let Some(row) = self.cursor_row(side) {
            self.put_cursor(side, row.saturating_add_signed(by));
        }
    }

    fn extend(&mut self, by: isize) {
        let side = self.workspace.active;
        if let Some(row) = self.cursor_row(side) {
            let start = *self.range_start.get_or_insert(row);
            self.step(by);
            self.mark_range(side, start, self.cursor_row(side).unwrap_or(row));
        }
    }

    fn choose_root(&mut self, side: Side) {
        self.focus(side);
        self.go(None, None);
    }

    /// Back in the history; from a file's text to the folder it was opened from.
    fn go_back(&mut self) {
        let tab = self.workspace.active_tab();
        if tab.folder().is_some() {
            self.workspace.navigate(crate::folder::FolderTab::go_back);
        } else {
            let id = tab.id.clone();
            self.close_tab(&id);
        }
    }

    fn show_about(&mut self) {
        let mut dialog = Dialog::new(self.texts.get("about.title"), Purpose::Info);
        dialog.lines = vec![self.texts.get("about.tagline")];
        let close = self.texts.get("about.close");
        self.dialog = Some(dialog.button(CONFIRM, close, Tone::Primary).focused());
    }
}
