//! Port: the disks of the machine as roots (ADR-0044, ADR-0066).

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use fdash_domain::{DomainError, RootId};

/// Where the machine may have a disk, whether or not one is there now. The id never changes, because it
/// is part of stored paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrivePlace {
    pub id: RootId,
    pub os_path: PathBuf,
    /// How the system calls the place (`C:`).
    pub label: String,
}

/// A disk that is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    /// The id of its place; of a disk that is taken out one from the identity of its file system, so that
    /// stored paths belong to that disk wherever it is connected (ADR-0066).
    pub id: RootId,
    pub os_path: PathBuf,
    /// How the system calls it.
    pub label: String,
    /// A USB stick or disk, or a card.
    pub removable: bool,
    pub volume: Volume,
}

/// What is known about the file system on a drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    /// Tells it from the one that comes to the same place after it, where the system has such a number.
    pub disk: Option<u64>,
    /// The name its owner gave it.
    pub name: Option<String>,
    pub writable: bool,
    /// Whether it can hold symbolic links.
    pub stores_links: bool,
}

impl Default for Volume {
    /// What most are, for a drive that has not said it.
    fn default() -> Self {
        Self {
            disk: None,
            name: None,
            writable: true,
            stores_links: true,
        }
    }
}

/// Called when the disks may have changed. It is called from any thread and returns at once.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// A watch of the disks; it ends when dropped.
pub type Watching = Box<dyn fmt::Debug + Send + Sync>;

/// The disks of the machine.
#[async_trait]
pub trait Drives: fmt::Debug + Send + Sync {
    /// The places that are known without a disk in them (the drive letters of Windows, the tree of Linux).
    /// Always the same.
    fn places(&self) -> Vec<DrivePlace>;

    /// What to call the disk of an id that has no place: one that names a disk which is taken out. `None`
    /// for an id that names none.
    fn absent_label(&self, id: &RootId) -> Option<String>;

    /// The disks there are now, in the order they are shown. One without a medium is left out. One that
    /// does not answer holds up nobody for long: it is told with what was known before.
    async fn present(&self) -> Vec<Drive>;

    /// Of [`Drives::present`] those that the places do not tell of: a disk whose id comes from the disk, and one
    /// that has no place. Only they are asked, so the start, which needs them, waits for no other drive.
    async fn beyond_places(&self) -> Vec<Drive>;

    /// Calls `changed` whenever the system tells that a disk came or went, and when a disk that was late has
    /// answered. Nothing is looked at on a schedule, and not everything is told: see ADR-0066.
    fn watch(&self, changed: Changed) -> Result<Watching, DomainError>;

    /// A number that changes when the disks may have changed. It is answered from what the system knows
    /// already: no disk is woken, waited for or opened.
    async fn state(&self) -> u64;

    /// The number of the disk that is in the drive at `os_path`; none when that is no drive, or it
    /// does not answer in time. Never what was known before: the disk may have been changed since.
    async fn disk(&self, os_path: &Path) -> Option<u64>;
}
