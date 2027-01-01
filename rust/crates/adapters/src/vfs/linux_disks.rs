//! The disks that Linux has mounted, as `/proc/self/mountinfo`, `/sys` and `/dev/disk` tell them (ADR-0066). No
//! disk is opened for it: the system knows all of this already.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

use super::mount_ids::folder_id;
use super::mounts::{MountLine, parse_mounts};

/// Folders of the system: what is mounted there is no disk of the user. Of `/run` the sticks of a desktop are.
const SYSTEM_FOLDERS: [&str; 12] = [
    "/boot", "/efi", "/dev", "/etc", "/nix", "/opt", "/proc", "/snap", "/sys", "/tmp", "/usr",
    "/var",
];

/// File systems that cannot hold symbolic links.
const WITHOUT_LINKS: [&str; 3] = ["exfat", "msdos", "vfat"];

/// What is asked of the system beside the mounts.
pub(super) trait SystemFacts {
    /// Where a symbolic link leads at last.
    fn real(&self, path: &Path) -> Option<PathBuf>;
    /// The text of a small file of `/sys`, without the line end.
    fn text(&self, path: &Path) -> Option<String>;
    /// The names in a folder of links, each with where it leads at last.
    fn links(&self, folder: &Path) -> Vec<(String, PathBuf)>;
}

/// A mounted disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LinuxDisk {
    /// From the name of the folder it is mounted on, as a mounted folder of the image has it.
    pub(super) id: String,
    pub(super) path: PathBuf,
    /// The name of the volume, else of the folder.
    pub(super) label: String,
    /// The number of its file system (`1A2B-3C4D`).
    pub(super) uuid: Option<String>,
    pub(super) removable: bool,
    pub(super) writable: bool,
    pub(super) stores_links: bool,
}

/// Each mounted block device once, in the order of the folders: not the one `/` is on, no loop or memory disk and
/// nothing of the system. Of several mounts of one device the one of the whole file system, else the first.
pub(super) fn mounted_disks(mountinfo: &[u8], system: &dyn SystemFacts) -> Vec<LinuxDisk> {
    let mut mounts: BTreeMap<PathBuf, MountLine> = BTreeMap::new();
    // Of mounts on one place the last one is on top.
    for mount in parse_mounts(mountinfo) {
        mounts.insert(mount.point.clone(), mount);
    }
    let device_of = |mount: &MountLine| {
        let source = Path::new(&mount.source);
        if !source.starts_with("/dev") {
            return None;
        }
        let device = system.real(source).unwrap_or_else(|| source.to_owned());
        let name = device.file_name()?.to_str()?.to_owned();
        let is_memory = ["loop", "ram", "zram"]
            .iter()
            .any(|kind| name.starts_with(kind));
        (!is_memory).then_some((name, device))
    };
    let of_the_tree = mounts.get(Path::new("/")).and_then(device_of);
    let mut chosen: BTreeMap<String, (&MountLine, PathBuf)> = BTreeMap::new();
    for mount in mounts.values() {
        let Some((name, device)) = device_of(mount) else {
            continue;
        };
        let is_tree = of_the_tree.as_ref().is_some_and(|(tree, _)| *tree == name);
        if is_tree || !is_of_the_user(&mount.point) {
            continue;
        }
        let known = chosen.entry(name).or_insert((mount, device));
        if mount.is_whole && !known.0.is_whole {
            known.0 = mount;
        }
    }
    let uuids = system.links(Path::new("/dev/disk/by-uuid"));
    let labels = system.links(Path::new("/dev/disk/by-label"));
    let mut found: Vec<_> = chosen.into_iter().collect();
    found.sort_by(|(_, (a, _)), (_, (b, _))| a.point.cmp(&b.point));
    let mut used = HashSet::from(["filesystem".to_owned()]);
    let disks = found.into_iter().map(|(name, (mount, device))| {
        let named = |links: &[(String, PathBuf)]| {
            let link = links.iter().find(|(_, target)| *target == device);
            link.map(|(name, _)| unescaped(name))
        };
        let folder = mount
            .point
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let folder = folder.unwrap_or_else(|| name.clone());
        let id = folder_id(&folder, &mount.point.to_string_lossy(), &used);
        used.insert(id.clone());
        LinuxDisk {
            id,
            path: mount.point.clone(),
            label: named(&labels).unwrap_or(folder),
            uuid: named(&uuids),
            removable: is_removable(&name, system, 0),
            writable: !mount.read_only,
            stores_links: !WITHOUT_LINKS.contains(&mount.file_system.as_str()),
        }
    });
    disks.collect()
}

fn is_of_the_user(point: &Path) -> bool {
    if point.parent().is_none() {
        return false;
    }
    if point.starts_with("/run") {
        return point.starts_with("/run/media");
    }
    !SYSTEM_FOLDERS
        .iter()
        .any(|system| point.starts_with(system))
}

/// Whether the device is `removable`, an SD card or on USB, itself or what it is made of (an encrypted stick).
fn is_removable(name: &str, system: &dyn SystemFacts, depth: u8) -> bool {
    let class = Path::new("/sys/class/block").join(name);
    let Some(device) = system.real(&class) else {
        return false;
    };
    let on_usb = device.components().any(|part| match part {
        Component::Normal(part) => part.to_str().is_some_and(|part| {
            let number = part.strip_prefix("usb");
            number.is_some_and(|number| number.chars().all(|one| one.is_ascii_digit()))
        }),
        _ => false,
    });
    // A partition says it in the folder of its disk.
    let disks = [Some(device.as_path()), device.parent()];
    let says = disks.into_iter().flatten().any(|folder| {
        system.text(&folder.join("removable")).as_deref() == Some("1")
            || system.text(&folder.join("device/type")).as_deref() == Some("SD")
    });
    on_usb
        || says
        || depth < 4
            && system
                .links(&device.join("slaves"))
                .iter()
                .any(|(slave, _)| is_removable(slave, system, depth + 1))
}

/// udev writes a space and other characters of a volume name as `\x20`.
fn unescaped(name: &str) -> String {
    let mut bytes = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let digits = after
            .get(1..3)
            .filter(|_| first == b'\\' && after.first() == Some(&b'x'));
        let value = digits
            .and_then(|digits| str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        if let Some(value) = value {
            bytes.push(value);
            rest = after.get(3..).unwrap_or_default();
        } else {
            bytes.push(first);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
#[path = "linux_disks_tests.rs"]
mod tests;
