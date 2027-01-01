//! The folders an undo changed itself, whose times therefore say nothing about the user.

use std::collections::HashMap;
use std::mem;

use fdash_domain::{Entry, ItemMark, Recognition, VfsPath};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    /// The undo made it: what it was right after.
    Made(ItemMark),
    /// It put items there or took them away. `before`: the folder as it was found before that, where that is known.
    Touched { before: Option<ItemMark> },
}

#[derive(Debug, Default)]
pub(in crate::executor) struct ChangedFolders(HashMap<VfsPath, Change>);

impl ChangedFolders {
    pub(super) fn is_known(&self, folder: &VfsPath) -> bool {
        self.0.contains_key(folder)
    }

    pub(super) fn touched(&mut self, folder: VfsPath, before: Option<ItemMark>) {
        self.0.entry(folder).or_insert(Change::Touched { before });
    }

    /// In an earlier attempt, which cannot tell any more what the folder was like.
    pub(super) fn changed_before(&mut self, folder: VfsPath) {
        self.touched(folder, None);
    }

    pub(super) fn made(&mut self, folder: &VfsPath, mark: ItemMark) {
        self.0.insert(folder.clone(), Change::Made(mark));
    }

    /// What the folder was that this undo made there. Another one can have its name by now, so ask the mark.
    pub(super) fn mark_of_made(&self, folder: &VfsPath) -> Option<&ItemMark> {
        match self.0.get(folder)? {
            Change::Made(mark) => Some(mark),
            Change::Touched { .. } => None,
        }
    }

    /// Whether somebody else changed the folder `now` at `folder` after the job, by `is_newer` of how it was before this undo
    /// changed it, or put another one there. `None` when what it looks like now tells.
    pub(super) fn was_newer(
        &self,
        folder: &VfsPath,
        now: &Entry,
        is_newer: impl Fn(&ItemMark) -> bool,
    ) -> Option<bool> {
        self.0.get(folder).map(|change| match change {
            Change::Made(mark) => !mark.is_marked_item(now),
            Change::Touched { before } => before.as_ref().is_some_and(|before| {
                before.recognise(now) == Recognition::Other || is_newer(before)
            }),
        })
    }

    pub(super) fn removed(&mut self, folder: &VfsPath) {
        self.0.remove(folder);
    }

    /// An item went from one place to another, with everything in it.
    pub(in crate::executor) fn moved(&mut self, from: &VfsPath, to: &VfsPath) {
        if !self.0.keys().any(|folder| from.contains(folder)) {
            return;
        }
        let known = mem::take(&mut self.0);
        self.0 = known
            .into_iter()
            .map(|(folder, change)| match from.relative_segments(&folder) {
                Some(rest) => (to.descendant(rest), change),
                None => (folder, change),
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use fdash_application::testing::test_path as p;
    use fdash_domain::{Entry, EntryKind, ItemMark};

    use super::ChangedFolders;

    /// The folder with this number, born and changed at these times.
    fn folder(path: &str, number: u64, time: i64) -> Entry {
        let mark = found(number, time);
        Entry {
            path: p(path),
            kind: EntryKind::Directory,
            size: None,
            mtime_ms: time,
            mode: None,
            is_hidden: false,
            symlink: None,
            shortcut: None,
            child_count: None,
            links: None,
            identity: mark.identity,
            born: mark.born,
            born_uncertain: false,
        }
    }

    /// Whether it had the time 1, or folder 1 is not there any more.
    fn was_newer(folders: &ChangedFolders, path: &str) -> Option<bool> {
        folders.was_newer(&p(path), &folder(path, 1, 1), |found| found.mtime_ms == 1)
    }

    fn found(number: u64, mtime_ms: i64) -> ItemMark {
        ItemMark {
            kind: EntryKind::Directory,
            size: None,
            mtime_ms,
            identity: Some(format!("local:1:{number}")),
            born: Some(number.to_string()),
            born_uncertain: false,
        }
    }

    #[test]
    fn a_moved_folder_takes_what_is_known_of_it_along() {
        let mut folders = ChangedFolders::default();
        folders.made(&p("/m/a/new"), found(1, 1));
        folders.touched(p("/m/a"), Some(found(1, 1)));
        folders.touched(p("/m/ab"), None);
        folders.moved(&p("/m/a"), &p("/m/b"));
        assert_eq!(folders.mark_of_made(&p("/m/b/new")), Some(&found(1, 1)));
        assert!(!folders.is_known(&p("/m/a/new")));
        assert_eq!(was_newer(&folders, "/m/b"), Some(true));
        assert_eq!(was_newer(&folders, "/m/ab"), Some(false));
        assert_eq!(was_newer(&folders, "/m/b/other"), None);
    }

    #[test]
    fn what_a_folder_was_like_before_the_first_change_stays_known() {
        let mut folders = ChangedFolders::default();
        folders.touched(p("/m/a"), Some(found(1, 1)));
        folders.touched(p("/m/a"), Some(found(1, 2)));
        assert_eq!(was_newer(&folders, "/m/a"), Some(true));
        folders.removed(&p("/m/a"));
        assert_eq!(was_newer(&folders, "/m/a"), None);
    }

    #[test]
    fn another_folder_at_the_place_of_a_known_one_is_newer() {
        let mut folders = ChangedFolders::default();
        folders.made(&p("/m/mine"), found(1, 5));
        folders.made(&p("/m/other"), found(2, 5));
        folders.touched(p("/m/still"), Some(found(1, 5)));
        folders.touched(p("/m/replaced"), Some(found(2, 5)));
        assert_eq!(was_newer(&folders, "/m/mine"), Some(false));
        assert_eq!(was_newer(&folders, "/m/other"), Some(true));
        assert_eq!(was_newer(&folders, "/m/still"), Some(false));
        assert_eq!(was_newer(&folders, "/m/replaced"), Some(true));
    }
}
