//! Changes on disk in a root.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::PathBuf;

use fdash_domain::{DomainError, DomainErrorCode, TEMPORARY_PREFIX, VfsPath};
use fdash_os::fs::{Folder, ItemKind};

use super::super::awake_disk::DiskUse;
use super::super::fs_error::{create_error, fs_error, io_error, path_error};
use super::super::platform_names::os_name;
use super::super::remove_tree::remove_tree;
use super::LocalVfs;
use super::place::{Located, Place};
use super::relation::equal_but_for_case;

/// Whether the changed item itself, too, must not be a link below its confinement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::vfs) enum Confined {
    Folders,
    FoldersAndItem,
}

impl LocalVfs {
    pub(super) fn make_folder(
        &self,
        path: &VfsPath,
        confine_to: Option<&VfsPath>,
    ) -> Result<(), DomainError> {
        let target = self.prepare(path, confine_to, Confined::Folders)?;
        target
            .call(&self.disk, DiskUse::Create, Folder::make_folder)
            .map_err(|error| create_error(&error, path))?;
        self.disk.made(&target.place.key.join(&target.name));
        Ok(())
    }

    pub(super) fn remove_item(&self, path: &VfsPath, recursive: bool) -> Result<(), DomainError> {
        let target = self.prepare(path, None, Confined::Folders)?;
        let Ok(stats) = target.stats(&self.disk) else {
            return Err(path_error(DomainErrorCode::NotFound, "Not found", path));
        };
        let removed = if stats.kind != ItemKind::Folder {
            target.remove_file(&self.disk)
        } else if recursive {
            remove_tree(&target.place.folder, &target.name)
        } else {
            target.call(&self.disk, DiskUse::Change, Folder::remove_folder)
        };
        removed.map_err(|error| match error.kind() {
            ErrorKind::DirectoryNotEmpty | ErrorKind::AlreadyExists => {
                io_error("Directory is not empty", path, "notEmpty")
            }
            _ => fs_error(&error, path),
        })
    }

    /// The located target of a change: the root is writable, also the one a link led into, and the confinement holds.
    pub(in crate::vfs) fn prepare(
        &self,
        path: &VfsPath,
        confine_to: Option<&VfsPath>,
        confined: Confined,
    ) -> Result<Located, DomainError> {
        if !self.capabilities.writable {
            let message = "This root is read-only";
            return Err(path_error(DomainErrorCode::RootReadOnly, message, path));
        }
        let mut located = self.locate(path)?;
        if let Some(confine_to) = confine_to
            && let Some(place) = self.check_confined(path, confine_to, confined)?
        {
            // The folder that was walked to without following a link, whatever the path leads to by now.
            located.place = place;
        }
        if self.leads_into_read_only(&located.place) {
            let message = "This folder leads into a root that is read-only";
            return Err(path_error(DomainErrorCode::RootReadOnly, message, path));
        }
        Ok(located)
    }

    /// Whether a link on the way to the folder at `place` led into a root that is read-only. A path without a link is
    /// judged by its own root alone, also where roots overlap.
    fn leads_into_read_only(&self, place: &Place) -> bool {
        if !self.places.has_read_only() {
            return false;
        }
        let real = (
            place.folder.real_path(),
            fdash_os::fs::real_path_of(&self.os_path),
        );
        let (Ok(folder), Ok(mut straight)) = real else {
            return false;
        };
        straight.push(&place.key);
        let is_straight = if self.capabilities.case_sensitive {
            folder.components().eq(straight.components())
        } else {
            equal_but_for_case(
                folder.as_os_str(),
                straight.components().collect::<PathBuf>().as_os_str(),
            )
        };
        !is_straight && self.places.is_read_only(&folder)
    }

    /// No existing item between `confine_to` and `path` is a link. Answers the folder of the item, reached that way;
    /// none when something on the way is missing.
    fn check_confined(
        &self,
        path: &VfsPath,
        confine_to: &VfsPath,
        confined: Confined,
    ) -> Result<Option<Place>, DomainError> {
        let refused = |message: &str| {
            DomainError::new(DomainErrorCode::OutsideRoot, message).with_details([
                ("path", path.to_string().into()),
                ("confineTo", confine_to.to_string().into()),
            ])
        };
        let Some(below) = confine_to.relative_segments(path) else {
            return Err(refused("The item lies outside its confinement"));
        };
        let mut place = self.open_folder(confine_to)?;
        let Some((last, folders)) = below.split_last() else {
            return Ok(None);
        };
        for name in folders {
            let name = os_name(name, path)?;
            let item = Located { place, name };
            match item.stats(&self.disk) {
                Ok(stats) if stats.kind == ItemKind::Link => {
                    return Err(refused("A symlink lies inside the confinement"));
                }
                Ok(stats) if stats.kind == ItemKind::Folder => {}
                // Nothing there, or nothing below it.
                _ => return Ok(None),
            }
            let entered = item.call(&self.disk, DiskUse::Metadata, Folder::folder);
            let Ok(folder) = entered else {
                return Err(refused("A symlink lies inside the confinement"));
            };
            place = Place {
                folder: folder.into(),
                key: item.place.key.join(&item.name),
            };
        }
        if confined == Confined::FoldersAndItem {
            let name = os_name(last, path)?;
            let folder = place.clone();
            let item = Located {
                place: folder,
                name,
            };
            if item
                .stats(&self.disk)
                .is_ok_and(|stats| stats.kind == ItemKind::Link)
            {
                return Err(refused("A symlink lies inside the confinement"));
            }
        }
        Ok(Some(place))
    }
}

pub(super) fn already_exists(path: &VfsPath) -> DomainError {
    path_error(DomainErrorCode::AlreadyExists, "Already exists", path)
}

/// A fresh, unlikely name, for content that is renamed into place.
pub(super) fn temporary_name() -> OsString {
    let id = uuid::Uuid::now_v7().as_u64_pair().1;
    format!("{TEMPORARY_PREFIX}{id:016x}").into()
}
