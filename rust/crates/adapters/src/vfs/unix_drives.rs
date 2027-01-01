//! The tree of Linux and the disks mounted in it (ADR-0066).

use std::io;
use std::path::{Path, PathBuf};

use fdash_application::ports::{Changed, DrivePlace, Volume, Watching};
use fdash_domain::{DomainError, RootId};
use fdash_os::fs::Root;

use super::linux_disks::{LinuxDisk, SystemFacts, mounted_disks};
use super::system_drives::{Connected, Identity, hash_of};

type Mounted = (
    Vec<DrivePlace>,
    Box<dyn Fn() -> Vec<Connected> + Send + Sync>,
    Box<dyn Fn() -> u64 + Send + Sync>,
    Box<dyn Fn(&Path) -> io::Result<Option<Volume>> + Send + Sync>,
);

/// The place `/`, what is mounted beside it, a number that changes with that, and what is on each.
pub(super) fn mounted() -> Result<Mounted, DomainError> {
    let tree = DrivePlace {
        id: RootId::parse("filesystem")?,
        os_path: PathBuf::from("/"),
        label: "File system".to_owned(),
    };
    let places = vec![tree.clone()];
    let connected = move || {
        let mut all = vec![Connected {
            place: tree.clone(),
            removable: false,
            identity: Identity::None,
        }];
        all.extend(read_disks().into_iter().filter_map(|disk| {
            let identity = match disk.uuid.filter(|_| disk.removable) {
                Some(uuid) => Identity::Named(uuid),
                None => Identity::None,
            };
            Some(Connected {
                place: DrivePlace {
                    id: RootId::parse(&disk.id).ok()?,
                    os_path: disk.path,
                    label: disk.label,
                },
                removable: disk.removable,
                identity,
            })
        }));
        all
    };
    let state = || {
        let disks = read_disks().into_iter();
        let seen: Vec<_> = disks
            .map(|disk| (disk.id, disk.path, disk.label, disk.uuid, disk.writable))
            .collect();
        hash_of(&seen)
    };
    let ask = |path: &Path| {
        if path.parent().is_none() {
            return Ok(Some(Volume::default()));
        }
        let disks = read_disks();
        let Some(disk) = disks.iter().find(|disk| disk.path == path) else {
            return Ok(None);
        };
        Ok(Some(Volume {
            // The device that is mounted here now: a call on the root finds the folder without it.
            disk: Root::open(path).and_then(|root| root.device()).ok(),
            name: None,
            writable: disk.writable,
            stores_links: disk.stores_links,
        }))
    };
    Ok((places, Box::new(connected), Box::new(state), Box::new(ask)))
}

/// Tells `changed` of everything that is mounted or unmounted.
pub(super) fn watch(changed: Changed) -> io::Result<Watching> {
    Ok(Box::new(fdash_os::fs::watch_mounts(move || changed())?))
}

fn read_disks() -> Vec<LinuxDisk> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the kernel answers it from memory, on a thread that may block"
    )]
    let mountinfo = std::fs::read("/proc/self/mountinfo").unwrap_or_default();
    mounted_disks(&mountinfo, &Sysfs)
}

/// `/sys` and the links of udev below `/dev`: reading them asks no disk.
struct Sysfs;

#[expect(
    clippy::disallowed_methods,
    reason = "the kernel and udev answer it from memory, on a thread that may block"
)]
impl SystemFacts for Sysfs {
    fn real(&self, path: &Path) -> Option<PathBuf> {
        std::fs::canonicalize(path).ok()
    }

    fn text(&self, path: &Path) -> Option<String> {
        let text = std::fs::read_to_string(path).ok()?;
        Some(text.trim_end().to_owned())
    }

    fn links(&self, folder: &Path) -> Vec<(String, PathBuf)> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let links = entries.filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((name, std::fs::canonicalize(entry.path()).ok()?))
        });
        links.collect()
    }
}
