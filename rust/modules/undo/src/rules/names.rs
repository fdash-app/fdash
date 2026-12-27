//! Which names are one name: that depends on the root.

use std::collections::HashMap;

use fdash_domain::{EntryName, RootKey, VfsPath, name_key, path_key};

#[derive(Debug, Clone, Default)]
pub(super) struct Names {
    /// Roots that take `A` and `a` for one name.
    ignoring_case: HashMap<RootKey, bool>,
}

impl Names {
    pub(super) fn add_root(&mut self, root: RootKey, case_sensitive: bool) {
        self.ignoring_case.insert(root, !case_sensitive);
    }

    fn is_case_sensitive(&self, root: &RootKey) -> bool {
        !self.ignoring_case.get(root).copied().unwrap_or(false)
    }

    pub(super) fn of_name(&self, root: &RootKey, name: &EntryName) -> String {
        name_key(name, self.is_case_sensitive(root))
    }

    pub(super) fn of_path(&self, path: &VfsPath) -> String {
        path_key(path, self.is_case_sensitive(path.root_key()))
    }
}
