//! Items that do not go back, for what the job did with them earlier: it knows them by names they do not have again.

use std::collections::HashMap;

use fdash_domain::VfsPath;

use super::names::Names;

#[derive(Debug, Clone)]
struct Stay {
    /// The name it would have if it had gone back.
    expected: VfsPath,
    /// The one it keeps.
    is_at: VfsPath,
}

#[derive(Debug, Default)]
pub(super) struct Stays {
    names: Names,
    by_expected: HashMap<String, Stay>,
}

/// `path` with `from` replaced by `to`, when it is `from` or something in it.
fn rebased(path: &VfsPath, from: &VfsPath, to: &VfsPath) -> Option<VfsPath> {
    let rest = from.relative_segments(path)?;
    Some(to.descendant(rest))
}

impl Stays {
    pub(super) fn new(names: Names) -> Self {
        Self {
            names,
            by_expected: HashMap::new(),
        }
    }

    /// Where the item is that the records call `path`.
    pub(super) fn find(&self, path: &VfsPath) -> VfsPath {
        if self.by_expected.is_empty() {
            return path.clone();
        }
        let mut ancestor = Some(path.clone());
        while let Some(name) = ancestor {
            if let Some(stay) = self.by_expected.get(&self.names.of_path(&name)) {
                // The records may call the folder by another case of its name.
                let rest = path.segments().get(name.segments().len()..);
                return stay.is_at.descendant(rest.unwrap_or_default());
            }
            ancestor = name.parent();
        }
        path.clone()
    }

    /// The step that took an item from `expected` to `recorded` is not taken back; the item is at `is_at`.
    pub(super) fn stays(&mut self, recorded: &VfsPath, expected: &VfsPath, is_at: VfsPath) {
        self.forget(recorded);
        let stay = Stay {
            expected: expected.clone(),
            is_at,
        };
        self.by_expected.insert(self.names.of_path(expected), stay);
    }

    /// The step that took an item from `expected` to `recorded` is taken back: the item went from `is_at` to `to`, and a
    /// folder takes along what stays in it.
    pub(super) fn went_back(
        &mut self,
        [recorded, expected]: [&VfsPath; 2],
        [is_at, to]: [&VfsPath; 2],
        is_folder: bool,
    ) {
        self.forget(recorded);
        if !is_folder || self.by_expected.is_empty() {
            return;
        }
        let moved = self.by_expected.drain().map(|(_, stay)| Stay {
            expected: rebased(&stay.expected, recorded, expected).unwrap_or(stay.expected),
            is_at: rebased(&stay.is_at, is_at, to).unwrap_or(stay.is_at),
        });
        let names = &self.names;
        let moved = moved.map(|stay| (names.of_path(&stay.expected), stay));
        self.by_expected = moved.collect();
    }

    /// Before the step nothing of the job had this name.
    fn forget(&mut self, recorded: &VfsPath) {
        self.by_expected.remove(&self.names.of_path(recorded));
    }
}
