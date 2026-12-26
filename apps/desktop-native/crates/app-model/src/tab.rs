//! A tab: a folder, or a file in a viewer.

use fdash_domain::VfsPath;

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
}

/// The viewer that shows a file, and what it opens the file with at the next start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FileView {
    /// The first byte that was seen.
    Text { place: u64 },
    /// The scale; without one it is fitted.
    Image { scale: Option<f64> },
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
            TabContent::File { .. } => None,
        }
    }

    pub fn folder_mut(&mut self) -> Option<&mut FolderTab> {
        match &mut self.content {
            TabContent::Folder(folder) => Some(folder),
            TabContent::File { .. } => None,
        }
    }

    /// The folder a new tab beside this one starts in.
    pub fn place(&self) -> Place {
        match &self.content {
            TabContent::Folder(folder) => folder.place.clone(),
            TabContent::File { path, .. } => path.parent(),
        }
    }

    pub fn opener(&self) -> Option<&TabId> {
        match &self.content {
            TabContent::Folder(_) => None,
            TabContent::File { opener, .. } => opener.as_ref(),
        }
    }

    pub fn is_file(&self) -> bool {
        matches!(self.content, TabContent::File { .. })
    }
}
