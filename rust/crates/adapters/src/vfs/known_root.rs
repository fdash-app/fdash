//! What the registry knows of each root, and what the disks that are there make of it.

use std::path::PathBuf;

use fdash_application::ports::{Drive, DrivePlace};
use fdash_domain::{DomainError, NameCharset, Root, RootCapabilities, RootId, RootKind, VfsPath};

use super::probes::{default_capabilities, probe_capabilities};
use super::system_drives::{is_same_place, not_connected};
use crate::storage_folder::StorageFolder;

/// A root and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Known {
    pub(super) root: Root,
    pub(super) os_path: PathBuf,
    pub(super) is_listed: bool,
    /// Its disk is not connected, or another one is where it was: nothing is reached through it.
    pub(super) is_missing: bool,
    /// The number of the disk that must be at the path, for a disk whose place may be taken by another one.
    pub(super) expected: Option<u64>,
}

impl Known {
    /// Where its files are; for a disk that is not there a path with nothing at it.
    pub(super) fn reachable(&self) -> PathBuf {
        if self.is_missing {
            not_connected()
        } else {
            self.os_path.clone()
        }
    }
}

/// The roots of the disks once `present` are there: those first, then the places without one, then the
/// disks of before. What one could do stays: a job may still wait for it.
pub(super) fn roots_after(
    places: &[DrivePlace],
    before: &[Known],
    present: &[Drive],
    makes_links: bool,
) -> Vec<Known> {
    let is_place = |id: &RootId| places.iter().any(|place| place.id == *id);
    let there = present
        .iter()
        .map(|drive| drive_root(drive, !is_place(&drive.id), makes_links));
    let mut now: Vec<Known> = there.collect();
    let is_present = |id: &RootId| present.iter().any(|drive| drive.id == *id);
    let of_before = |id: &RootId| before.iter().find(|known| known.root.path.root_id() == id);
    for place in places.iter().filter(|place| !is_present(&place.id)) {
        let known = of_before(&place.id).cloned();
        let known = known.unwrap_or_else(|| empty_place(place, makes_links));
        // A disk with an id of its own is in this place: it is not reached as the place.
        let is_taken = present
            .iter()
            .any(|drive| is_same_place(&drive.os_path, &place.os_path));
        now.push(Known {
            is_listed: false,
            is_missing: is_taken,
            ..known
        });
    }
    let gone = before.iter().filter(|known| {
        let id = known.root.path.root_id();
        !is_present(id) && !is_place(id)
    });
    now.extend(gone.map(|known| Known {
        is_listed: false,
        is_missing: true,
        ..known.clone()
    }));
    now
}

pub(super) fn folder_root(folder: &StorageFolder) -> Result<Known, DomainError> {
    let id = RootId::parse(&folder.id)?;
    let mut capabilities = probe_capabilities(&folder.path, folder.writable);
    // A declaration sets only the characters; UTF-8 and the length stay as probed.
    if folder.windows_names
        && let Some(rules) = &mut capabilities.name_rules
    {
        rules.charset = NameCharset::Windows;
    }
    Ok(Known {
        root: Root {
            path: VfsPath::root(id),
            label: folder.name.as_str().into(),
            volume_name: None,
            kind: None,
            capabilities,
        },
        os_path: folder.path.clone(),
        is_listed: true,
        is_missing: false,
        expected: None,
    })
}

/// The root of a place that no disk was seen in.
pub(super) fn empty_place(place: &DrivePlace, makes_links: bool) -> Known {
    Known {
        root: Root {
            path: VfsPath::root(place.id.clone()),
            label: place.label.as_str().into(),
            volume_name: None,
            kind: Some(RootKind::Disk),
            capabilities: RootCapabilities {
                supports_symlinks: makes_links,
                ..default_capabilities(true)
            },
        },
        os_path: place.os_path.clone(),
        is_listed: false,
        is_missing: false,
        expected: None,
    }
}

/// The root of a disk that is there. One that is not at the place of its id is `checked`: another disk may
/// come to where it is.
fn drive_root(drive: &Drive, checked: bool, makes_links: bool) -> Known {
    let volume = &drive.volume;
    let kind = if drive.removable {
        RootKind::Removable
    } else {
        RootKind::Disk
    };
    Known {
        root: Root {
            path: VfsPath::root(drive.id.clone()),
            label: drive.label.as_str().into(),
            volume_name: volume.name.as_deref().map(Into::into),
            kind: Some(kind),
            capabilities: RootCapabilities {
                supports_symlinks: makes_links && volume.stores_links,
                ..default_capabilities(volume.writable)
            },
        },
        os_path: drive.os_path.clone(),
        is_listed: true,
        is_missing: false,
        expected: volume.disk.filter(|_| checked),
    }
}
