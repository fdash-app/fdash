//! Where all roots are on this machine, so that what lies behind a link can be told in the terms of the storage.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use fdash_domain::{EntryName, RootId, VfsPath};

use super::platform_names::os_names;
use super::root_of_path::{Parts, holder};

/// One root, as a path behind a link is compared with it.
#[derive(Debug)]
pub(super) struct StoragePlace {
    id: RootId,
    folder: PathBuf,
    case_sensitive: bool,
    writable: bool,
    /// Where the folder really is, asked when first needed and only of a root that is read-only.
    real: OnceLock<Option<PathBuf>>,
}

impl StoragePlace {
    pub(super) fn new(id: RootId, folder: PathBuf, case_sensitive: bool, writable: bool) -> Self {
        Self {
            id,
            folder,
            case_sensitive,
            writable,
            real: OnceLock::new(),
        }
    }

    fn real(&self) -> PathBuf {
        let real = self
            .real
            .get_or_init(|| fdash_os::fs::real_path_of(&self.folder).ok());
        real.clone().unwrap_or_else(|| self.folder.clone())
    }
}

/// All roots of the storage.
#[derive(Debug, Default)]
pub(super) struct StoragePlaces(Vec<StoragePlace>);

impl StoragePlaces {
    pub(super) fn new(places: Vec<StoragePlace>) -> Self {
        Self(places)
    }

    /// The item of the storage that `path`, an absolute path of the system, names: by its text alone.
    pub(super) fn item_at(&self, path: &Path) -> Option<VfsPath> {
        let given = Parts::of(path)?;
        let roots = self.0.iter();
        let roots = roots.map(|place| (place, place.folder.clone(), place.case_sensitive));
        let (place, names) = holder(&given, roots)?;
        let names = names.iter();
        let names = names.map(|name| EntryName::from_bytes(name.as_encoded_bytes()));
        let names = names.collect::<Result<Vec<_>, _>>().ok()?;
        let item = VfsPath::root(place.id.clone()).with_segments(names);
        os_names(&item).is_ok().then_some(item)
    }

    pub(super) fn has_read_only(&self) -> bool {
        self.0.iter().any(|place| !place.writable)
    }

    /// Whether the folder that really is at `real` belongs to a root that nothing may be written into: the deepest root
    /// around it says so. So a link from a root that may be written does not open the one that may not.
    pub(super) fn is_read_only(&self, real: &Path) -> bool {
        let Some(given) = Parts::of(real) else {
            return false;
        };
        let roots = self.0.iter();
        let roots = roots.map(|place| {
            // A writable root is compared as it is configured, which asks no disk.
            let folder = if place.writable {
                place.folder.clone()
            } else {
                place.real()
            };
            (place.writable, folder, place.case_sensitive)
        });
        // `holder` prefers the root around the folder to the folder itself; here the deepest root counts.
        let mut best: Option<(usize, bool)> = None;
        for (writable, folder, case_sensitive) in roots {
            let Some(folder) = Parts::of(&folder) else {
                continue;
            };
            if given.below(&folder, case_sensitive).is_some()
                && best.is_none_or(|(depth, _)| folder.depth() > depth)
            {
                best = Some((folder.depth(), writable));
            }
        }
        best.is_some_and(|(_, writable)| !writable)
    }
}
