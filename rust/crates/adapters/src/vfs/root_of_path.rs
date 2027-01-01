//! Which root holds a path of the system, by its text alone.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf, Prefix};

/// What a path is on: a drive, a share of a server, or the one tree of Unix.
#[derive(Debug, PartialEq, Eq)]
enum Volume {
    Tree,
    Drive(u8),
    Share(String, String),
}

/// Which of the roots holds `given`, and the names below it: a root that holds it as an item wins over the root it
/// is; then the deeper one. Each root with its folder and whether its names tell upper from lower case.
pub(super) fn holder<'a, T>(
    given: &Parts<'a>,
    roots: impl Iterator<Item = (T, PathBuf, bool)>,
) -> Option<(T, Vec<&'a OsStr>)> {
    let mut best: Option<((bool, usize), T, Vec<&'a OsStr>)> = None;
    for (root, folder, case_sensitive) in roots {
        let Some(folder) = Parts::of(&folder) else {
            continue;
        };
        let Some(names) = given.below(&folder, case_sensitive) else {
            continue;
        };
        let rank = (!names.is_empty(), folder.depth());
        if best.as_ref().is_none_or(|(other, ..)| rank > *other) {
            best = Some((rank, root, names.to_vec()));
        }
    }
    best.map(|(_, root, names)| (root, names))
}

/// A path taken apart, so that `D:\`, `d:` and `\\?\D:\` begin alike, and both ways to write a share.
#[derive(Debug)]
pub(super) struct Parts<'a> {
    volume: Volume,
    names: Vec<&'a OsStr>,
}

impl<'a> Parts<'a> {
    /// `None` for a path that is not absolute, goes up with `..`, or is on a device.
    pub(super) fn of(path: &'a Path) -> Option<Self> {
        let mut volume = Volume::Tree;
        let mut names = Vec::new();
        let mut rooted = false;
        for component in path.components() {
            match component {
                Component::Prefix(prefix) => volume = volume_of(prefix.kind())?,
                Component::RootDir => rooted = true,
                Component::CurDir => {}
                Component::ParentDir => return None,
                Component::Normal(name) => names.push(name),
            }
        }
        rooted.then_some(Self { volume, names })
    }

    /// The names of `self` below `folder`, when it is that folder or inside it; names compare as the
    /// disk of the folder does.
    pub(super) fn below(&self, folder: &Parts<'_>, case_sensitive: bool) -> Option<&[&'a OsStr]> {
        let same = |(one, other): (&&OsStr, &&OsStr)| same_name(one, other, case_sensitive);
        let inside = self.volume == folder.volume
            && self.names.len() >= folder.names.len()
            && folder.names.iter().zip(&self.names).all(same);
        inside.then(|| self.names.get(folder.names.len()..).unwrap_or_default())
    }

    /// How many names deep it is.
    pub(super) fn depth(&self) -> usize {
        self.names.len()
    }
}

fn volume_of(prefix: Prefix<'_>) -> Option<Volume> {
    let lower = |text: &OsStr| text.to_string_lossy().to_lowercase();
    match prefix {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            Some(Volume::Drive(letter.to_ascii_uppercase()))
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            Some(Volume::Share(lower(server), lower(share)))
        }
        Prefix::Verbatim(_) | Prefix::DeviceNS(_) => None,
    }
}

/// Without case as NTFS and SMB compare: letter by letter, each in upper case where that is one letter. A
/// name that is no text is the same only as itself.
fn same_name(one: &OsStr, other: &OsStr, case_sensitive: bool) -> bool {
    let upper = |character: char| {
        let mut upper = character.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(only), None) => only,
            _ => character,
        }
    };
    match (one.to_str(), other.to_str()) {
        (Some(one), Some(other)) if !case_sensitive => {
            one.chars().map(upper).eq(other.chars().map(upper))
        }
        _ => one == other,
    }
}
