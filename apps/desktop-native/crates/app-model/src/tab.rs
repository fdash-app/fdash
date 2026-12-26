//! A tab: a folder, a file in a viewer, or a page of a plugin's own.

use fdash_contracts::HostToFrameInitFilesItem;
use fdash_domain::VfsPath;
use fdash_json::Json;

use crate::folder::{FolderTab, RowName, ViewOptions};
use crate::image::is_image_name;
use crate::place::Place;

pub type TabId = String;

/// What a tab shows.
#[derive(Debug, Clone, PartialEq)]
pub enum TabContent {
    Folder(FolderTab),
    /// A file, opened from the tab `opener`.
    File {
        path: VfsPath,
        opener: Option<TabId>,
        view: FileView,
    },
    Page(OwnPage),
}

/// A page of a plugin that has a tab of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnPage {
    /// Without a version: an updated plugin opens the tab with its new page.
    pub id: String,
    /// Its title when it was opened: the tab has its name before the plugins are known.
    pub title: String,
    /// The folder it was opened in.
    pub folder: VfsPath,
    /// What was marked then, until the page saves a state, which stands for them; they are never stored.
    pub files: Option<Vec<HostToFrameInitFilesItem>>,
    pub opener: Option<TabId>,
    /// What the page saved to be where it was when it is loaded again.
    pub state: Option<Json>,
}

/// The viewer that shows a file, and what it opens the file with at the next start.
#[derive(Debug, Clone, PartialEq)]
pub enum FileView {
    /// The first byte that was seen.
    Text { place: u64 },
    /// The scale; without one it is fitted.
    Image { scale: Option<f64> },
    /// The page of a plugin's viewer, by the viewer's id, and what it saved to show the same place again.
    Page { viewer: String, state: Option<Json> },
}

impl FileView {
    /// The viewer for a file of this name.
    pub fn of(name: &str) -> Self {
        if is_image_name(name) {
            Self::Image { scale: None }
        } else {
            Self::Text { place: 0 }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: TabId,
    pub locked: bool,
    pub content: TabContent,
}

impl Tab {
    pub fn of_folder(
        id: TabId,
        place: Place,
        options: ViewOptions,
        cursor: Option<RowName>,
    ) -> Self {
        Self {
            id,
            locked: false,
            content: TabContent::Folder(FolderTab::new(place, options, cursor)),
        }
    }

    pub fn folder(&self) -> Option<&FolderTab> {
        match &self.content {
            TabContent::Folder(folder) => Some(folder),
            TabContent::File { .. } | TabContent::Page(_) => None,
        }
    }

    pub fn folder_mut(&mut self) -> Option<&mut FolderTab> {
        match &mut self.content {
            TabContent::Folder(folder) => Some(folder),
            TabContent::File { .. } | TabContent::Page(_) => None,
        }
    }

    /// The folder a new tab beside this one starts in.
    pub fn place(&self) -> Place {
        match &self.content {
            TabContent::Folder(folder) => folder.place.clone(),
            TabContent::File { path, .. } => path.parent(),
            TabContent::Page(page) => Some(page.folder.clone()),
        }
    }

    pub fn opener(&self) -> Option<&TabId> {
        match &self.content {
            TabContent::Folder(_) => None,
            TabContent::File { opener, .. } => opener.as_ref(),
            TabContent::Page(page) => page.opener.as_ref(),
        }
    }

    pub fn is_file(&self) -> bool {
        matches!(self.content, TabContent::File { .. })
    }

    /// Whether the page of a plugin shows it.
    pub fn is_page(&self) -> bool {
        match &self.content {
            TabContent::Folder(_) => false,
            TabContent::File { view, .. } => matches!(view, FileView::Page { .. }),
            TabContent::Page(_) => true,
        }
    }

    /// The content of a copy. What a page of a plugin's own saved may name what only one page may write to, so its
    /// copy starts without it.
    pub fn copy(&self) -> TabContent {
        match &self.content {
            TabContent::Page(page) => TabContent::Page(OwnPage {
                state: None,
                ..page.clone()
            }),
            content => content.clone(),
        }
    }
}
