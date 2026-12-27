//! All that is in a root, to compare it.

use std::collections::BTreeMap;

use fdash_application::ports::{BlockingVfs, ListOptions};
use fdash_application::testing::InMemoryVfs;
use fdash_domain::{EntryKind, VfsPath};

/// Every item by path, with the content of files.
pub(super) type Tree = BTreeMap<String, String>;

pub(super) fn in_root(path: &VfsPath) -> String {
    let text = path.to_string();
    let root = format!("/{}", path.root_id().as_str());
    text.strip_prefix(&root).unwrap().to_owned()
}

pub(super) fn add_items(vfs: &InMemoryVfs, folder: &VfsPath, tree: &mut Tree) {
    let listed = BlockingVfs::list(vfs, folder, &ListOptions::default()).unwrap();
    for entry in listed.entries {
        let item = match entry.kind {
            EntryKind::File => {
                let text = vfs.read_text(&in_root(&entry.path)).unwrap();
                format!("file {text}")
            }
            kind => kind.as_str().to_owned(),
        };
        tree.insert(entry.path.to_string(), item);
        if entry.kind == EntryKind::Directory {
            add_items(vfs, &entry.path, tree);
        }
    }
}
