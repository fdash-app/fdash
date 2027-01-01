//! Makes links, and compares where two of them lead.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use fdash_domain::{DomainError, DomainErrorCode, VfsPath};
use fdash_os::fs::StoredLink;

use super::super::awake_disk::DiskUse;
use super::super::fs_error::{create_error, fs_error, path_error};
use super::super::platform_names::os_names;
use super::LocalVfs;
use super::place::Located;
use super::writing::Confined;

impl LocalVfs {
    /// A link to an item of this root.
    pub(super) fn make_link(&self, path: &VfsPath, target: &VfsPath) -> Result<(), DomainError> {
        if target.root_key() != self.root.root_key() {
            let message = "A symlink target must be in the same root";
            return Err(DomainError::new(DomainErrorCode::OutsideRoot, message)
                .with_details([("target", target.to_string().into())]));
        }
        let mut destination = self.os_path.clone();
        destination.extend(os_names(target)?);
        let located = self.link_place(path)?;
        let to_folder = self.stats_of_folder(target).is_ok();
        self.link_to(path, &located, &destination, to_folder)
    }

    /// Where a link is to be made.
    pub(in crate::vfs) fn link_place(&self, path: &VfsPath) -> Result<Located, DomainError> {
        if !self.capabilities.supports_symlinks {
            let message = "This root does not support symlinks";
            let root = self.root.root_key().as_str().into();
            return Err(DomainError::new(DomainErrorCode::Unsupported, message)
                .with_details([("root", root)]));
        }
        self.prepare(path, None, Confined::Folders)
    }

    /// Makes at `located`, which is `path`, a link that leads to `destination`, an absolute path of the system.
    pub(in crate::vfs) fn link_to(
        &self,
        path: &VfsPath,
        located: &Located,
        destination: &Path,
        to_folder: bool,
    ) -> Result<(), DomainError> {
        let folder = located.place.folder.real_path();
        let folder = folder.map_err(|error| fs_error(&error, path))?;
        let text = self.link_text(&folder, destination);
        located
            .call(&self.disk, DiskUse::Create, |folder, name| {
                folder.make_link(name, text.as_os_str(), to_folder)
            })
            .map_err(|error| create_error(&error, path))
    }

    /// The text of a link in the folder `from` that leads to `destination`: relative when both are in one root, which
    /// keeps working when that root is mounted elsewhere (another container path); else the absolute path.
    fn link_text(&self, from: &Path, destination: &Path) -> PathBuf {
        let (folder, target) = (self.places.item_at(from), self.places.item_at(destination));
        let (Some(folder), Some(target)) = (folder, target) else {
            return destination.to_path_buf();
        };
        match (os_names(&folder), os_names(&target)) {
            (Ok(from), Ok(to)) if folder.root_id() == target.root_id() => relative(&from, &to),
            _ => destination.to_path_buf(),
        }
    }

    /// What the link at `path` says.
    pub(in crate::vfs) fn stored_link(&self, path: &VfsPath) -> Result<StoredLink, DomainError> {
        let located = self.locate(path)?;
        let read = located.call(&self.disk, DiskUse::Metadata, |folder, name| {
            folder.read_link(name)
        });
        read.map_err(|error| match error.kind() {
            std::io::ErrorKind::InvalidInput => {
                path_error(DomainErrorCode::ValidationError, "Not a link", path)
            }
            _ => fs_error(&error, path),
        })
    }
}

/// The way from the folder `from` to `to`, both below one root: up to their common folder, then down;
/// `.` when they are equal.
fn relative(from: &[OsString], to: &[OsString]) -> PathBuf {
    let common = from.iter().zip(to).take_while(|(a, b)| a == b).count();
    let up = from.iter().skip(common).map(|_| OsStr::new(".."));
    let way: PathBuf = up
        .chain(to.iter().skip(common).map(OsString::as_os_str))
        .collect();
    if way.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        way
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use super::relative;

    #[test]
    fn a_relative_way_goes_up_to_the_common_folder() {
        let way = |from: &[&str], to: &[&str]| {
            let names = |names: &[&str]| names.iter().map(OsString::from).collect::<Vec<_>>();
            relative(&names(from), &names(to))
        };
        assert_eq!(way(&["a", "b"], &["a", "c", "d"]), Path::new("../c/d"));
        assert_eq!(way(&[], &["a"]), Path::new("a"));
        assert_eq!(way(&["a"], &["a"]), Path::new("."));
        assert_eq!(way(&["a", "b"], &["a"]), Path::new(".."));
    }
}
