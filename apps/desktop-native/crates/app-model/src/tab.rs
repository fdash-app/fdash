//! A tab: a folder, or the text of a file.

use fdash_domain::VfsPath;

use crate::folder::{FolderTab, RowName, ViewOptions};
use crate::place::Place;

pub type TabId = String;

/// What a tab shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabContent {
    Folder(FolderTab),
    /// The text of a file, opened from the tab `opener`.
    Text {
        path: VfsPath,
        opener: Option<TabId>,
        /// The first byte that was seen, for the next start.
        place: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
            TabContent::Text { .. } => None,
        }
    }

    pub fn folder_mut(&mut self) -> Option<&mut FolderTab> {
        match &mut self.content {
            TabContent::Folder(folder) => Some(folder),
            TabContent::Text { .. } => None,
        }
    }

    /// The folder a new tab beside this one starts in.
    pub fn place(&self) -> Place {
        match &self.content {
            TabContent::Folder(folder) => folder.place.clone(),
            TabContent::Text { path, .. } => path.parent(),
        }
    }

    pub fn opener(&self) -> Option<&TabId> {
        match &self.content {
            TabContent::Folder(_) => None,
            TabContent::Text { opener, .. } => opener.as_ref(),
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self.content, TabContent::Text { .. })
    }
}
