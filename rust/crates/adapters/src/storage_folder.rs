//! One folder of the storage that is given by its place: mounted into the container, or listed by who starts.

use std::path::PathBuf;

/// What a root on the local filesystem is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageFolder {
    /// Part of every stored path (bookmarks, jobs), so it must not change from one start to the next.
    pub id: String,
    /// What it is called.
    pub name: String,
    pub path: PathBuf,
    pub writable: bool,
    /// It stores only what Windows can (`windowsNames`, G45); the probe cannot tell that everywhere.
    pub windows_names: bool,
}
