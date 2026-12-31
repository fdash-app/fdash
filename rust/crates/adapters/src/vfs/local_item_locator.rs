//! The real paths of items in the local roots, for the desktop app (ADR-0062).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fdash_application::ports::ItemLocator;
use fdash_domain::{DomainError, DomainErrorCode, EntryName, RootId, VfsPath};

use super::LocalRootRegistry;
use super::platform_names::os_names;
use super::root_of_path::Parts;

#[derive(Debug)]
pub struct LocalItemLocator {
    roots: Arc<LocalRootRegistry>,
}

impl LocalItemLocator {
    pub fn new(roots: Arc<LocalRootRegistry>) -> Self {
        Self { roots }
    }
}

impl ItemLocator for LocalItemLocator {
    fn os_path(&self, path: &VfsPath) -> Result<String, DomainError> {
        if path.mount().is_some() {
            return Err(no_path(
                "An item in a mounted file has no path of the system",
            ));
        }
        let mut found = self.roots.folder_of_root(path.root_id())?;
        found.extend(os_names(path)?);
        // Written with the system's own separators, which Explorer insists on.
        let found: PathBuf = found.components().collect();
        let text = found.into_os_string().into_string();
        text.map_err(|_| no_path("This name cannot be written as text"))
    }

    fn item_at(&self, os_path: &OsStr) -> Result<Option<VfsPath>, DomainError> {
        let given = Parts::of(Path::new(os_path));
        let given =
            given.ok_or_else(|| no_path("Only an absolute path without '..' is an item"))?;
        let mut best: Option<((bool, usize), RootId, &[&OsStr])> = None;
        for (id, folder, case_sensitive) in self.roots.folders() {
            let Some(folder) = Parts::of(&folder) else {
                continue;
            };
            let Some(names) = given.below(&folder, case_sensitive) else {
                continue;
            };
            // A root that holds it as an item wins over the root it is; then the deeper one.
            let rank = (!names.is_empty(), folder.depth());
            if best.as_ref().is_none_or(|(other, ..)| rank > *other) {
                best = Some((rank, id, names));
            }
        }
        best.map(|(_, id, names)| item_of(id, names)).transpose()
    }
}

/// The item `names` below `root`, each name one that `os_path` would write the same way again.
fn item_of(id: RootId, names: &[&OsStr]) -> Result<VfsPath, DomainError> {
    let root = VfsPath::root(id);
    let names = names.iter();
    let names = names.map(|name| EntryName::from_bytes(name.as_encoded_bytes()));
    let item = names
        .collect::<Result<Vec<_>, _>>()
        .map(|names| root.with_segments(names))
        .and_then(|item| os_names(&item).map(|_| item));
    item.map_err(|_| no_path("This name is none that an item of fdash can have"))
}

fn no_path(message: &str) -> DomainError {
    DomainError::new(DomainErrorCode::Unsupported, message)
}

#[cfg(test)]
mod tests {
    use std::path::{MAIN_SEPARATOR, Path};
    use std::sync::Arc;

    use fdash_application::ports::{Clock, ItemLocator as _};
    use fdash_contracts::RootConfig;
    use fdash_domain::{DomainErrorCode, EntryName, MountSpec, ProviderId, RootId, VfsPath};

    use super::LocalItemLocator;
    use crate::system::SystemClock;
    use crate::vfs::LocalRootRegistry;

    fn locator(folder: &str) -> LocalItemLocator {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let root = RootConfig {
            id: "work".into(),
            path: folder.into(),
            label: None,
            writable: true,
            windows_names: None,
        };
        LocalItemLocator::new(Arc::new(LocalRootRegistry::open(&[root], &clock).unwrap()))
    }

    fn below(names: &[&[u8]]) -> VfsPath {
        let names = names
            .iter()
            .map(|name| EntryName::from_bytes(name).unwrap());
        VfsPath::root(RootId::parse("work").unwrap()).with_segments(names.collect::<Vec<_>>())
    }

    #[test]
    fn joins_the_names_to_the_folder_of_the_root() {
        let folder = env!("CARGO_MANIFEST_DIR");
        let found = locator(folder)
            .os_path(&below(&[b"a b", b"c.txt"]))
            .unwrap();
        let expected = Path::new(folder).join("a b").join("c.txt");
        assert_eq!(Path::new(&found), expected);
        assert!(found.ends_with(&format!("a b{MAIN_SEPARATOR}c.txt")));
    }

    #[test]
    fn a_mounted_file_and_an_unknown_root_have_no_path() {
        let locator = locator(env!("CARGO_MANIFEST_DIR"));
        let mounted = VfsPath::mount_root(MountSpec {
            source: below(&[b"a.zip"]),
            provider_id: ProviderId::parse("acme.zip").unwrap(),
        })
        .unwrap();
        let error = locator.os_path(&mounted).unwrap_err();
        assert_eq!(error.code, DomainErrorCode::Unsupported);
        let unknown = VfsPath::root(RootId::parse("other").unwrap());
        let error = locator.os_path(&unknown).unwrap_err();
        assert_eq!(error.code, DomainErrorCode::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_no_text_has_no_path() {
        let locator = locator(env!("CARGO_MANIFEST_DIR"));
        let error = locator.os_path(&below(&[b"a\xff"])).unwrap_err();
        assert_eq!(error.code, DomainErrorCode::Unsupported);
    }
}
