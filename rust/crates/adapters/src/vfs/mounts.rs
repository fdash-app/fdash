//! The folders mounted into a container, as `/proc/self/mountinfo` of Linux tells them (ADR-0064).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use super::mount_ids::folder_id;
use crate::storage_folder::StorageFolder;

/// Folders of the system, with everything below them.
const SYSTEM_FOLDERS: [&str; 5] = ["/proc", "/sys", "/dev", "/etc", "/run"];

/// File systems that hold no files of anybody.
const PSEUDO_FILE_SYSTEMS: [&str; 22] = [
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "nsfs",
    "proc",
    "pstore",
    "ramfs",
    "rpc_pipefs",
    "securityfs",
    "sysfs",
    "tmpfs",
    "tracefs",
];

/// The folders mounted into the container this runs in, read once at the start. `own` are fdash's folders.
pub fn read_mounts(own: &[&Path]) -> std::io::Result<Vec<StorageFolder>> {
    #[expect(
        clippy::disallowed_methods,
        reason = "read once, before anything is served"
    )]
    let mountinfo = std::fs::read("/proc/self/mountinfo")?;
    #[expect(
        clippy::disallowed_methods,
        reason = "read once, before anything is served"
    )]
    // One that cannot be asked is shown: what is wrong with it shows when it is opened.
    let is_folder = |path: &Path| std::fs::metadata(path).map_or(true, |found| found.is_dir());
    Ok(mounted_folders(&mountinfo, own, is_folder))
}

/// The storage in `mountinfo`: every folder mounted somewhere, but not the root of the file system, what
/// belongs to the system, `own` (fdash's own folders, with what is below them) or a pseudo file system. Of
/// nested mounts the outermost alone. `is_folder` tells a folder from a single mounted file.
pub fn mounted_folders(
    mountinfo: &[u8],
    own: &[&Path],
    is_folder: impl Fn(&Path) -> bool,
) -> Vec<StorageFolder> {
    // Of mounts on one place the last one is on top. The order of paths puts a folder before what is in it.
    let mounts: BTreeMap<PathBuf, MountLine> = parse_mounts(mountinfo)
        .map(|mount| (mount.point.clone(), mount))
        .collect();
    let mut outer: Vec<(PathBuf, bool)> = Vec::new();
    for (path, mount) in mounts {
        let is_system = SYSTEM_FOLDERS.iter().any(|system| path.starts_with(system));
        let is_own = own.iter().any(|own| path.starts_with(own));
        let is_inside = outer.iter().any(|(other, _)| path.starts_with(other));
        let is_pseudo = PSEUDO_FILE_SYSTEMS.contains(&&*mount.file_system);
        if path.parent().is_none() || is_system || is_own || is_inside || is_pseudo {
            continue;
        }
        if is_folder(&path) {
            outer.push((path, mount.read_only));
        }
    }
    named(outer)
}

/// The folders with their names and ids, in the order of their paths.
fn named(mounts: Vec<(PathBuf, bool)>) -> Vec<StorageFolder> {
    let mut used = HashSet::new();
    let mut names = HashSet::new();
    let folders = mounts.into_iter().map(|(path, read_only)| {
        let text = path.to_string_lossy().into_owned();
        let name = path
            .file_name()
            .map_or_else(|| text.clone(), |name| name.to_string_lossy().into_owned());
        // The first by path has the name; a later one of the same name shows where it is.
        let is_first = names.insert(name.clone());
        let id = folder_id(&name, &text, &used);
        used.insert(id.clone());
        StorageFolder {
            id,
            name: if is_first { name } else { text },
            path,
            writable: !read_only,
            windows_names: false,
        }
    });
    folders.collect()
}

/// One line of mountinfo.
pub(super) struct MountLine {
    pub(super) point: PathBuf,
    /// Whether it is the whole file system that is mounted, not a folder in it.
    #[cfg_attr(
        not(any(unix, test)),
        expect(dead_code, reason = "read for the disks of Linux")
    )]
    pub(super) is_whole: bool,
    pub(super) read_only: bool,
    pub(super) file_system: String,
    /// What is mounted: `/dev/sda1`, a server or a name.
    #[cfg_attr(
        not(any(unix, test)),
        expect(dead_code, reason = "read for the disks of Linux")
    )]
    pub(super) source: String,
}

/// Every line that says a mount.
pub(super) fn parse_mounts(mountinfo: &[u8]) -> impl Iterator<Item = MountLine> + '_ {
    mountinfo
        .split(|byte| *byte == b'\n')
        .filter_map(parse_line)
}

/// `36 35 98:0 / /data/media rw,noatime shared:1 - ext4 /dev/sda1 rw`: the mount point is the fifth field,
/// the file system the first after the `-`.
fn parse_line(line: &[u8]) -> Option<MountLine> {
    let fields: Vec<&[u8]> = line.split(|byte| *byte == b' ').collect();
    let point = unescaped(fields.get(4)?);
    let options = fields.get(5)?;
    let separator = 6 + fields.get(6..)?.iter().position(|field| *field == b"-")?;
    let file_system = String::from_utf8_lossy(fields.get(separator + 1)?).into_owned();
    let source = fields.get(separator + 2).copied().unwrap_or_default();
    let super_options = fields.get(separator + 3).copied().unwrap_or_default();
    let is_read_only = |options: &[u8]| options.split(|byte| *byte == b',').any(|one| one == b"ro");
    Some(MountLine {
        point: path_of(&point),
        is_whole: fields.get(3) == Some(&&b"/"[..]),
        read_only: is_read_only(options) || is_read_only(super_options),
        file_system,
        source: String::from_utf8_lossy(&unescaped(source)).into_owned(),
    })
}

/// mountinfo writes a space, a tab, a newline and a backslash as `\040`, `\011`, `\012` and `\134`.
fn unescaped(field: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(field.len());
    let mut rest = field;
    while let Some((&first, after)) = rest.split_first() {
        let octal = after.get(..3).filter(|_| first == b'\\');
        let value = octal
            .and_then(|digits| str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        if let Some(value) = value {
            bytes.push(value);
            rest = after.get(3..).unwrap_or_default();
        } else {
            bytes.push(first);
            rest = after;
        }
    }
    bytes
}

#[cfg(unix)]
fn path_of(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt as _;
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

/// There is no mountinfo here; the tests of the parser run all the same.
#[cfg(not(unix))]
fn path_of(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
#[path = "mounts_tests.rs"]
mod tests;
