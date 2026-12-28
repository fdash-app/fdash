//! A file or folder as plugin code gets it.

use fdash_contracts::plugin_runtime::{self as runtime, PathSegmentText};
use fdash_domain::{Entry, EntryKind, VfsPath};

use super::to_runtime_segment;

pub fn to_runtime_entry(entry: &Entry) -> runtime::Entry {
    let kind = match entry.kind {
        EntryKind::File => runtime::EntryKind::File,
        EntryKind::Directory => runtime::EntryKind::Directory,
        EntryKind::Symlink => runtime::EntryKind::Symlink,
        EntryKind::Other => runtime::EntryKind::Other,
    };
    runtime::Entry {
        name: name_of(&entry.path),
        kind,
        size: entry.size,
        mtime_ms: Some(entry.mtime_ms),
        child_count: entry.child_count,
        writable: None,
    }
}

/// The top of a root goes by the id of its root, that of a mount by the name of its file.
fn name_of(path: &VfsPath) -> runtime::PathSegment {
    let file = || path.mount().and_then(|mount| mount.source.name());
    let root = || {
        let val = path.root_id().as_str().into();
        runtime::PathSegment::Text(PathSegmentText { val })
    };
    let name = path.name().or_else(file);
    name.map_or_else(root, to_runtime_segment)
}
