//! What the system says about an item.

use super::FileTime;

/// What kind of item a name stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    File,
    Folder,
    /// A symbolic link; on Windows also a junction.
    Link,
    /// A device, a socket or a pipe.
    Other,
}

/// What the system says about an item, or about a link itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub kind: ItemKind,
    pub size: u64,
    pub modified: FileTime,
    /// The last change of the content or of what is known about it.
    pub changed: FileTime,
    /// Absent where the filesystem keeps none.
    pub created: Option<FileTime>,
    /// Permission bits; 0 on Windows.
    pub mode: u32,
    /// Names of the file (hard links).
    pub links: u64,
    pub device: u64,
    /// 0 where the filesystem reports none.
    pub inode: u64,
    /// Whether the system hides the item, see [`ItemLook::is_hidden`].
    pub is_hidden: bool,
}

/// What a listing tells about an item. Nothing in it shows whether two items are one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemLook {
    pub kind: ItemKind,
    pub size: u64,
    pub modified: FileTime,
    /// Permission bits; 0 on Windows.
    pub mode: u32,
    /// Whether the system hides the item. Windows says it by an attribute of the item (of a link by the link's own). Linux
    /// says it by a name that starts with a dot, so an open item that was asked about itself, without its name, is not
    /// hidden there.
    pub is_hidden: bool,
}

impl Stats {
    pub fn look(&self) -> ItemLook {
        ItemLook {
            kind: self.kind,
            size: self.size,
            modified: self.modified,
            mode: self.mode,
            is_hidden: self.is_hidden,
        }
    }

    /// Whether both are one item, and the filesystem can tell.
    pub fn is_same_item(&self, other: &Self) -> bool {
        self.inode != 0 && self.inode == other.inode && self.device == other.device
    }
}
