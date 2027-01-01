//! A root on the local filesystem.

mod child_counts;
mod held_items;
mod link_targets;
mod links;
mod listing;
mod new_file;
mod new_part;
mod pins;
mod place;
mod reading;
mod relation;
mod renaming;
mod replacing;
mod shortcuts;
mod syncing;
mod writing;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use fdash_application::ports::{
    BlockingVfs, ByteReader, Clock, FileReplacement, FileWriter, ListOptions, ListingReader,
    OpenedContent, ReadOptions, RenameOptions, WriteOptions,
};
use fdash_domain::{DirectoryListing, DomainError, Entry, RootCapabilities, VfsPath};
use fdash_os::fs::{Folder, Stats};

use super::FileCallWatch;
use super::awake_disk::DiskUse;
use super::fs_error::fs_error;
use super::item_identity::identity_of;
use super::storage_places::{StoragePlace, StoragePlaces};
use super::watched_root::WatchedRoot;

pub(super) use relation::{EntryRelation, equal_but_for_case, relate_entries};
pub(super) use renaming::{into_itself, rename_located};
pub(super) use writing::Confined;

/// A configured root on the local filesystem (brief 5, 12).
///
/// Every call opens the root and follows the path from there to the folder it needs, through links to
/// anywhere: a link behaves as what it leads to (ADR-0065). From then on it works in the opened folder,
/// item by item, so nothing that happens to the path meanwhile leads it to another place, and an item that
/// is a link is the link itself. In a job a folder path also has to keep leading to one real folder
/// (`pins`).
///
/// Names are the bytes on the disk, so those that are not valid UTF-8 survive.
#[derive(Debug)]
pub struct LocalVfs {
    root: VfsPath,
    os_path: PathBuf,
    capabilities: RootCapabilities,
    expected_disk: Option<u64>,
    clock: Arc<dyn Clock>,
    disk: Arc<WatchedRoot>,
    /// All roots of the storage, this one among them.
    places: Arc<StoragePlaces>,
    /// The looks at targets of links that nobody waits for any more.
    stuck_looks: Arc<AtomicUsize>,
    /// Present in a job.
    pins: Option<pins::Pins>,
}

/// What [`LocalVfs::new`] needs.
#[derive(Debug)]
pub struct LocalVfsOptions {
    pub root: VfsPath,
    pub os_path: PathBuf,
    pub capabilities: RootCapabilities,
    /// Every call fails while another disk is there.
    pub expected_disk: Option<u64>,
    /// Measures how slow the disk is, and the time for counting.
    pub clock: Arc<dyn Clock>,
    /// Watches the calls of a job; nobody looks at that of the server.
    pub calls: Arc<FileCallWatch>,
}

impl LocalVfs {
    pub fn new(options: LocalVfsOptions) -> Self {
        let places = vec![StoragePlace::new(
            options.root.root_id().clone(),
            options.os_path.clone(),
            options.capabilities.case_sensitive,
            options.capabilities.writable,
        )];
        Self {
            places: Arc::new(StoragePlaces::new(places)),
            stuck_looks: Arc::default(),
            pins: None,
            root: options.root,
            os_path: options.os_path,
            capabilities: options.capabilities,
            expected_disk: options.expected_disk,
            clock: options.clock,
            disk: Arc::new(WatchedRoot::new(options.calls)),
        }
    }

    /// Where this root is, as links of all roots are compared with it.
    pub(super) fn place(&self) -> StoragePlace {
        StoragePlace::new(
            self.root.root_id().clone(),
            self.os_path.clone(),
            self.capabilities.case_sensitive,
            self.capabilities.writable,
        )
    }

    /// What lies behind links is told in the terms of these roots.
    pub(super) fn set_places(&mut self, places: Arc<StoragePlaces>) {
        self.places = places;
    }

    /// From now on each folder path has to keep leading to the same real folder.
    pub(super) fn pin(&mut self) {
        self.pins = Some(pins::Pins::default());
    }

    pub(super) fn disk(&self) -> &WatchedRoot {
        &self.disk
    }

    /// About a folder, links followed.
    pub(super) fn stats_of_folder(&self, dir: &VfsPath) -> Result<Stats, DomainError> {
        let place = self.open_folder(dir)?;
        let key = if dir.is_root() {
            Path::new("..")
        } else {
            &place.key
        };
        self.look(&place.folder, key)
            .map_err(|error| fs_error(&error, dir))
    }

    fn look(&self, folder: &Folder, key: &Path) -> std::io::Result<Stats> {
        self.disk.call(DiskUse::Metadata, key, || folder.stats())
    }
}

impl BlockingVfs for LocalVfs {
    fn root(&self) -> &VfsPath {
        &self.root
    }

    fn capabilities(&self) -> &RootCapabilities {
        &self.capabilities
    }

    fn list(&self, dir: &VfsPath, options: &ListOptions) -> Result<DirectoryListing, DomainError> {
        self.list_folder(dir, options)
    }

    fn open_listing(
        self: Arc<Self>,
        dir: &VfsPath,
        options: &ListOptions,
    ) -> Result<Box<dyn ListingReader>, DomainError> {
        self.listing_in_parts(dir, options)
    }

    fn stat(&self, path: &VfsPath) -> Result<Entry, DomainError> {
        self.look_up(path)
    }

    fn stat_followed(&self, path: &VfsPath) -> Result<Entry, DomainError> {
        self.look_through(path)
    }

    fn folder_lineage(&self, dir: &VfsPath) -> Result<Vec<String>, DomainError> {
        let place = self.open_folder(dir)?;
        let read = || place.folder.lineage();
        let lineage = self.disk.call(DiskUse::Metadata, &place.key, read);
        let lineage = lineage.map_err(|error| fs_error(&error, dir))?;
        Ok(lineage.iter().filter_map(identity_of).collect())
    }

    fn read(
        &self,
        path: &VfsPath,
        options: ReadOptions,
    ) -> Result<OpenedContent<Box<dyn ByteReader>>, DomainError> {
        self.read_file(path, options)
    }

    fn free_space(&self, dir: &VfsPath) -> Result<Option<u64>, DomainError> {
        let place = self.open_folder(dir)?;
        let ask = || place.folder.free_space();
        let free = self.disk.call(DiskUse::Metadata, &place.key, ask);
        free.map(Some).map_err(|error| fs_error(&error, dir))
    }

    fn mkdir(&self, path: &VfsPath, confine_to: Option<&VfsPath>) -> Result<(), DomainError> {
        self.make_folder(path, confine_to)
    }

    fn write(
        &self,
        path: &VfsPath,
        data: &mut dyn ByteReader,
        options: &WriteOptions,
    ) -> Result<(), DomainError> {
        self.write_file(path, data, options)
    }

    fn create(
        self: Arc<Self>,
        path: &VfsPath,
        options: &WriteOptions,
    ) -> Result<Box<dyn FileWriter>, DomainError> {
        Ok(Box::new(self.new_file(path, options)?))
    }

    fn open_to_replace(&self, path: &VfsPath) -> Result<Box<dyn FileReplacement>, DomainError> {
        self.open_replacement(path)
    }

    fn symlink(&self, path: &VfsPath, target: &VfsPath) -> Result<(), DomainError> {
        self.make_link(path, target)
    }

    fn rename(
        &self,
        from: &VfsPath,
        to: &VfsPath,
        options: &RenameOptions,
    ) -> Result<(), DomainError> {
        self.rename_item(from, to, options)
    }

    fn sync(&self, paths: &[VfsPath]) -> Result<(), DomainError> {
        self.sync_items(paths)
    }

    fn remove(&self, path: &VfsPath, recursive: bool) -> Result<(), DomainError> {
        self.remove_item(path, recursive)
    }
}
