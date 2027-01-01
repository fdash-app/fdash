//! One item of a folder, as every provider describes it, and a page of a listing.

use crate::vfs_path::VfsPath;

text_enum! {
    EntryKind {
        File = "file",
        Directory = "directory",
        Symlink = "symlink",
        Other = "other",
    }
}

/// A file, directory, symlink or other item in a listing. Its name is the last segment of its path; in
/// TypeScript the root directory has an empty one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: VfsPath,
    pub kind: EntryKind,
    /// Size in bytes; absent for directories and when unknown.
    pub size: Option<u64>,
    /// Modification time in whole milliseconds since the Unix epoch; negative before 1970.
    pub mtime_ms: i64,
    /// POSIX mode bits, only when the root supports POSIX permissions.
    pub mode: Option<u32>,
    pub is_hidden: bool,
    /// Present for symlinks.
    pub symlink: Option<Symlink>,
    /// Present for a file that is a shortcut of Windows to a folder of the storage: that folder, by the text of the
    /// shortcut alone. The entry stays the file it is.
    pub shortcut: Option<Box<VfsPath>>,
    /// Number of direct children of a directory, hidden ones included. Present only for directories
    /// whose provider counted them; absent when not computed (too many folders, time budget spent,
    /// no permission, a symlink, or a provider that does not count).
    pub child_count: Option<u64>,
    /// Which item this is on the machine that holds it (device and file number): equal for two paths
    /// that lead to one item, also through different roots. Only `VfsProvider::stat` fills it, absent
    /// when the provider cannot tell. Hard links of one file share it, so equal identities of files
    /// still need `RootRegistry::same_entry`. Never sent to a client.
    pub identity: Option<String>,
    /// When the item was created, in nanoseconds since 1970 as decimal text: a rename or an edit keeps
    /// it, and it tells an item from a later one that got the file number of a deleted one, unless the
    /// creation time can repeat (`StepIntent::proof`). Only `VfsProvider::stat` fills it. Never sent to a
    /// client.
    pub born: Option<String>,
    /// `born` may be the time of the last change instead: they are equal, as for every item written at
    /// once, and a filesystem that keeps no creation time reports that one in its place.
    pub born_uncertain: bool,
    /// How many names (hard links) a file has. Only `VfsProvider::stat` fills it, where the filesystem
    /// tells it. Never sent to a client with an entry.
    pub links: Option<u64>,
}

impl Entry {
    /// A folder, or a link that leads to one: items can be put into it.
    pub fn leads_to_folder(&self) -> bool {
        let link = self.symlink.as_ref();
        self.kind == EntryKind::Directory
            || link.is_some_and(|link| link.target_kind == Some(EntryKind::Directory))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Symlink {
    /// Set only when the target lies in a root of the storage.
    pub target: Option<VfsPath>,
    /// What the target is: a file, a directory or something else, never a link. Absent for a link that leads nowhere
    /// or in a circle; on Windows the link itself says it, and the target is not looked at.
    pub target_kind: Option<EntryKind>,
}

/// One page of a directory listing (brief 9, envelope `{ entries, complete, cursor? }`). v1 providers
/// return everything at once; clients already handle further pages, so paged listings of huge
/// directories need no contract change. Every name is representable, so no item is ever dropped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DirectoryListing {
    pub entries: Vec<Entry>,
    /// Opaque token for the next page; `None` when the listing is complete.
    pub cursor: Option<String>,
}
