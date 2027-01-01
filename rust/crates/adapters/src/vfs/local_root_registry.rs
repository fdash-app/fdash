//! The roots on the local filesystem, for the server.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

use async_trait::async_trait;
use fdash_application::ports::{
    BlockingRoots, Clock, Drive, DrivePlace, Drives, RenameOptions, RootRegistry, VfsProvider,
};
use fdash_contracts::{WorkerRoot, WorkerRootProvider, WorkerRootProviderLocal};
use fdash_core_api::wire::capabilities_to_dto;
use fdash_domain::{DomainError, DomainErrorCode, DriveRoot, Root, RootId, VfsPath};

use super::FileCallWatch;
use super::file_threads::FileThreads;
use super::known_root::{Known, empty_place, folder_root, roots_after};
use super::local_roots::{LocalRoot, LocalRoots};
use super::pooled_vfs::PooledVfs;
use super::system_drives::drive_letter;
use crate::storage_folder::StorageFolder;

/// The roots on the local filesystem: folders of the storage, or the disks of the machine (ADR-0044,
/// ADR-0066). A disk that is not there stays known, so a path on it stays valid; only the list tells which are
/// there.
#[derive(Debug)]
pub struct LocalRootRegistry {
    clock: Arc<dyn Clock>,
    drives: Option<Arc<dyn Drives>>,
    /// The places of the drives.
    places: Vec<DrivePlace>,
    /// Whether this process can make links at all: on Windows not every user may.
    makes_links: bool,
    /// Replaced as a whole when a drive changed; calls that run keep theirs.
    current: RwLock<Arc<Reach>>,
}

/// All known roots, ready for calls.
#[derive(Debug)]
struct Reach {
    configured: Vec<Known>,
    /// The disks there are, in their order, then the places without one and the disks seen before.
    drives: Vec<Known>,
    providers: HashMap<RootId, PooledVfs>,
    roots: Arc<LocalRoots>,
}

impl LocalRootRegistry {
    /// Finds out what the disk of each root can do. Blocks: it is part of the start.
    pub fn open(folders: &[StorageFolder], clock: &Arc<dyn Clock>) -> Result<Self, DomainError> {
        Self::open_with(folders, None, clock)
    }

    /// [`LocalRootRegistry::open`] with `drives` as further roots. Asks no drive: one that does not answer must
    /// not hold up the start, and nothing is written to a drive to find out what it can do.
    pub fn open_with(
        folders: &[StorageFolder],
        drives: Option<Arc<dyn Drives>>,
        clock: &Arc<dyn Clock>,
    ) -> Result<Self, DomainError> {
        let configured = folders.iter().map(folder_root);
        let configured = configured.collect::<Result<Vec<_>, _>>()?;
        let places = drives
            .as_ref()
            .map_or_else(Vec::new, |drives| drives.places());
        let mut roots = configured.iter().map(|known| &known.root.capabilities);
        let makes_links = cfg!(unix) || roots.any(|root| root.supports_symlinks);
        let of_place = |place| empty_place(place, makes_links);
        let of_places = places.iter().map(of_place).collect();
        let current = Reach::new(configured, of_places, clock, &HashMap::new())?;
        Ok(Self {
            clock: Arc::clone(clock),
            drives,
            places,
            makes_links,
            current: RwLock::new(Arc::new(current)),
        })
    }

    /// The drive letter of every root that is a whole drive of Windows: of a disk that is there, else of one
    /// that was there and may come back, else the letter's own.
    pub fn drive_letters(&self) -> Vec<DriveRoot> {
        let current = self.current();
        let mut all: Vec<&Known> = current.all().collect();
        all.sort_by_key(|known| {
            let is_place = self.is_place(known.root.path.root_id());
            (!known.is_listed, is_place)
        });
        let mut found: Vec<DriveRoot> = Vec::new();
        for known in all {
            let Some(letter) = drive_letter(&known.os_path) else {
                continue;
            };
            if found.iter().all(|drive| drive.letter != letter) {
                let root_id = known.root.path.root_id().clone();
                found.push(DriveRoot { letter, root_id });
            }
        }
        found
    }

    /// How a job worker reaches a root: its OS path and what it can do.
    pub fn describe_for_worker(&self, id: &RootId) -> Option<WorkerRoot> {
        let known = self.known(id).ok()?;
        Some(WorkerRoot {
            id: id.as_str().into(),
            capabilities: capabilities_to_dto(&known.root.capabilities),
            provider: WorkerRootProvider::Local(WorkerRootProviderLocal {
                os_path: known.reachable().to_string_lossy().as_ref().into(),
                disk: known.expected,
            }),
        })
    }

    /// The configured roots nothing may be written into, as a job worker reaches them.
    pub fn read_only_for_workers(&self) -> Vec<WorkerRoot> {
        let current = self.current();
        let configured = current.configured.iter();
        let read_only = configured.filter(|known| !known.root.capabilities.writable);
        let ids = read_only.map(|known| known.root.path.root_id());
        ids.filter_map(|id| self.describe_for_worker(id)).collect()
    }

    /// Every root that can be reached, with its folder and whether its disk tells names apart by case; the
    /// configured ones first.
    pub(super) fn folders(&self) -> Vec<(RootId, PathBuf, bool)> {
        let current = self.current();
        let folders = current
            .all()
            .filter(|known| !known.is_missing)
            .map(|known| {
                let id = known.root.path.root_id().clone();
                (
                    id,
                    known.os_path.clone(),
                    known.root.capabilities.case_sensitive,
                )
            });
        folders.collect()
    }

    /// Where a root is on this machine.
    pub(super) fn folder_of_root(&self, id: &RootId) -> Result<PathBuf, DomainError> {
        let known = self.known(id)?;
        if known.is_missing {
            let root = known.root.path;
            return Err(
                DomainError::new(DomainErrorCode::IoError, "This disk is not connected")
                    .with_details([
                        ("path", root.to_string().into()),
                        ("reason", "rootMissing".into()),
                    ]),
            );
        }
        Ok(known.os_path)
    }

    fn is_place(&self, id: &RootId) -> bool {
        self.places.iter().any(|place| place.id == *id)
    }

    /// The root of an id: one that was seen, or that of a disk that is taken out and was not seen yet.
    fn known(&self, id: &RootId) -> Result<Known, DomainError> {
        if let Ok(known) = self.current().known(id) {
            return Ok(known.clone());
        }
        let label = self
            .drives
            .as_ref()
            .and_then(|drives| drives.absent_label(id));
        let label = label.ok_or_else(|| unknown_root(id))?;
        let place = DrivePlace {
            id: id.clone(),
            os_path: PathBuf::new(),
            label,
        };
        Ok(Known {
            is_missing: true,
            ..empty_place(&place, self.makes_links)
        })
    }

    fn pooled(&self, id: &RootId) -> Result<PooledVfs, DomainError> {
        if let Ok(pooled) = self.current().pooled(id) {
            return Ok(pooled.clone());
        }
        let absent = vec![self.known(id)?];
        let reach = Reach::new(Vec::new(), absent, &self.clock, &HashMap::new())?;
        reach.pooled(id).cloned()
    }

    fn current(&self) -> Arc<Reach> {
        let current = self.current.read();
        Arc::clone(&current.unwrap_or_else(PoisonError::into_inner))
    }

    /// Asks which drives there are and what is on them.
    async fn look_at_drives(&self) -> Result<(), DomainError> {
        let Some(drives) = &self.drives else {
            return Ok(());
        };
        self.keep(&drives.present().await)
    }

    /// What the start needs to know of the disks: those that a stored path names by what only they tell
    /// (ADR-0066). The other places are asked at the first listing.
    pub async fn look_beyond_places(&self) -> Result<(), DomainError> {
        let Some(drives) = &self.drives else {
            return Ok(());
        };
        self.keep(&drives.beyond_places().await)
    }

    fn keep(&self, present: &[Drive]) -> Result<(), DomainError> {
        let mut current = self.current.write();
        let current = current
            .as_mut()
            .unwrap_or_else(|poisoned| poisoned.get_mut());
        let now = roots_after(&self.places, &current.drives, present, self.makes_links);
        if now != current.drives {
            let configured = current.configured.clone();
            let next = Reach::new(configured, now, &self.clock, &current.providers)?;
            **current = Arc::new(next);
        }
        Ok(())
    }
}

impl Reach {
    /// A root keeps its threads of `before`: those that a dead disk holds still count.
    fn new(
        configured: Vec<Known>,
        drives: Vec<Known>,
        clock: &Arc<dyn Clock>,
        before: &HashMap<RootId, PooledVfs>,
    ) -> Result<Self, DomainError> {
        let known = || configured.iter().chain(&drives);
        let local = known().map(|known| LocalRoot {
            id: known.root.path.root_id().clone(),
            os_path: known.reachable(),
            capabilities: known.root.capabilities.clone(),
            disk: known.expected,
        });
        let roots = LocalRoots::new(local, clock, &Arc::new(FileCallWatch::default()));
        let providers = known().map(|known| {
            let id = known.root.path.root_id();
            let threads = before.get(id).map(PooledVfs::shared_threads);
            let threads = threads.unwrap_or_else(|| Arc::new(FileThreads::new()));
            Ok((
                id.clone(),
                PooledVfs::with_threads(roots.provider(id)?, threads),
            ))
        });
        Ok(Self {
            providers: providers.collect::<Result<_, DomainError>>()?,
            configured,
            drives,
            roots: Arc::new(roots),
        })
    }

    fn all(&self) -> impl Iterator<Item = &Known> {
        self.configured.iter().chain(&self.drives)
    }

    fn known(&self, id: &RootId) -> Result<&Known, DomainError> {
        let known = self.all().find(|known| known.root.path.root_id() == id);
        known.ok_or_else(|| unknown_root(id))
    }

    fn pooled(&self, id: &RootId) -> Result<&PooledVfs, DomainError> {
        self.providers.get(id).ok_or_else(|| unknown_root(id))
    }
}

fn unknown_root(id: &RootId) -> DomainError {
    DomainError::new(DomainErrorCode::NotFound, format!("Unknown root '{id}'"))
        .with_details([("rootId", id.as_str().into())])
}

#[async_trait]
impl RootRegistry for LocalRootRegistry {
    async fn list(&self) -> Vec<Root> {
        // The roots were made once already, so making them again does not fail.
        let _changed = self.look_at_drives().await;
        let current = self.current();
        let listed = current.all().filter(|known| known.is_listed);
        listed.map(|known| known.root.clone()).collect()
    }

    fn root(&self, id: &RootId) -> Result<Root, DomainError> {
        Ok(self.known(id)?.root)
    }

    fn provider(&self, id: &RootId) -> Result<Arc<dyn VfsProvider>, DomainError> {
        Ok(Arc::new(self.pooled(id)?))
    }

    async fn disk(&self, id: &RootId) -> Option<u64> {
        let known = self.known(id).ok()?;
        if known.is_missing {
            return None;
        }
        self.drives.as_ref()?.disk(&known.os_path).await
    }

    async fn same_device(&self, a: &VfsPath, b: &VfsPath) -> bool {
        let current = self.current();
        let Ok(pooled) = current.pooled(a.root_id()) else {
            return false;
        };
        let (roots, a, b) = (Arc::clone(&current.roots), a.clone(), b.clone());
        let same = pooled.threads().run(move || Ok(roots.same_device(&a, &b)));
        same.await.unwrap_or(false)
    }

    async fn same_entry(&self, a: &VfsPath, b: &VfsPath) -> Result<bool, DomainError> {
        let current = self.current();
        let Ok(pooled) = current.pooled(a.root_id()) else {
            return Ok(false);
        };
        let (roots, a, b) = (Arc::clone(&current.roots), a.clone(), b.clone());
        pooled.threads().run(move || roots.same_entry(&a, &b)).await
    }

    async fn rename_across_roots(
        &self,
        from: &VfsPath,
        to: &VfsPath,
        options: RenameOptions,
    ) -> Result<(), DomainError> {
        let current = self.current();
        let pooled = current.pooled(from.root_id())?;
        let (roots, from, to) = (Arc::clone(&current.roots), from.clone(), to.clone());
        let rename = move || roots.rename_across_roots(&from, &to, &options);
        pooled.threads().run(rename).await
    }

    async fn dispose(&self) {
        // Every call opens what it needs and closes it.
    }
}
