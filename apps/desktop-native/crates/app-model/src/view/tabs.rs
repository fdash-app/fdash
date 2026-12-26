//! The tabs and the path row of a panel.

use super::{Crumb, PathView, TabView};
use crate::app::App;
use crate::listing::Entry;
use crate::place::trail_places;
use crate::tab::{Tab, TabContent};
use crate::titles::tab_titles;
use crate::workspace::Side;

impl App {
    pub fn active_side(&self) -> Side {
        self.workspace.active
    }

    pub fn panel_label(&self, side: Side) -> String {
        self.texts.get(match side {
            Side::Left => "panel.left",
            Side::Right => "panel.right",
        })
    }

    pub fn tabs(&self, side: Side) -> Vec<TabView> {
        let panel = self.workspace.panel(side);
        // Both panels together, so that equal names are told apart across them.
        let all: Vec<_> = self
            .workspace
            .tabs()
            .map(|tab| self.names_to(tab))
            .collect();
        let before = match side {
            Side::Left => 0,
            Side::Right => self.workspace.panel(Side::Left).tabs().len(),
        };
        let titles = tab_titles(&all).into_iter().skip(before);
        let tabs = panel.tabs().iter().zip(titles).enumerate();
        tabs.map(|(index, (tab, title))| {
            let is_active = index == panel.active_index();
            TabView {
                id: tab.id.clone(),
                close_label: self
                    .texts
                    .fill("panel.closeTab", &[("title", &title.title)]),
                title,
                icon: match &tab.content {
                    TabContent::File { .. } => Some("row-file"),
                    TabContent::Page(_) => Some("plugin"),
                    TabContent::Folder(folder) if folder.place.is_none() => Some("roots"),
                    TabContent::Folder(_) => None,
                },
                is_active,
                is_current: is_active && side == self.workspace.active,
                is_locked: tab.locked,
            }
        })
        .collect()
    }

    /// The names from the root to what a tab shows.
    pub(super) fn names_to(&self, tab: &Tab) -> Vec<String> {
        let path = match &tab.content {
            TabContent::Page(page) => return vec![page.title.clone()],
            TabContent::File { path, .. } => Some(path.clone()),
            TabContent::Folder(folder) => folder.place.clone(),
        };
        let places = trail_places(&path);
        if places.is_empty() {
            return vec![self.texts.get("panel.roots")];
        }
        places.iter().map(|path| self.name_of(path)).collect()
    }

    /// The name of a folder, for a root its label.
    fn name_of(&self, path: &fdash_domain::VfsPath) -> String {
        if let Some(name) = path.name() {
            return name.to_string();
        }
        let id = path.root_id().to_string();
        let root = self
            .roots
            .iter()
            .find(|root| root.name.as_str() == Some(&*id));
        root.map_or(id, Entry::text)
    }

    pub fn path(&self, side: Side) -> PathView {
        if let Some(text) = self
            .path_edit
            .as_ref()
            .filter(|_| side == self.workspace.active)
        {
            let label = self.texts.get("panel.pathInput");
            return PathView::Edited {
                label,
                text: text.clone(),
            };
        }
        let tab = self.workspace.panel(side).active();
        let (place, trail) = match &tab.content {
            TabContent::Folder(folder) => (folder.place.clone(), folder.trail.clone()),
            TabContent::File { path, .. } => (Some(path.clone()), Some(path.clone())),
            TabContent::Page(page) => (Some(page.folder.clone()), Some(page.folder.clone())),
        };
        let mut is_ahead = false;
        let mut crumbs = vec![Crumb {
            text: "/".to_owned(),
            place: None,
            is_ahead: false,
            is_current: place.is_none(),
        }];
        if place.is_none() {
            is_ahead = true;
        }
        for path in trail_places(&trail) {
            let is_current = place.as_ref() == Some(&path);
            crumbs.push(Crumb {
                text: self.name_of(&path),
                place: Some(path),
                is_ahead,
                is_current,
            });
            is_ahead |= is_current;
        }
        PathView::Crumbs(crumbs)
    }
}
