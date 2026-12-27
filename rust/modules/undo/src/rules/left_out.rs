//! What an undo leaves as it is, and why.

use std::collections::HashSet;

use fdash_domain::VfsPath;

/// The values are explained in the contract (`LeftOutSchema`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    Gone,
    Changed,
    FolderChanged,
    NameTaken,
    Uncertain,
    ReplacedFile,
    NotEmpty,
    Copied,
    Edited,
    Deleted,
    PluginFile,
    RootReadOnly,
    RootGone,
}

impl Reason {
    /// Whether an undo asked for later may take the item back. What is gone may have gone back already.
    fn may_go_later(self) -> bool {
        match self {
            Self::Changed
            | Self::FolderChanged
            | Self::NameTaken
            | Self::Uncertain
            | Self::NotEmpty
            | Self::RootReadOnly
            | Self::RootGone => true,
            Self::Gone
            | Self::ReplacedFile
            | Self::Copied
            | Self::Edited
            | Self::Deleted
            | Self::PluginFile => false,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::Changed => "changed",
            Self::FolderChanged => "folderChanged",
            Self::NameTaken => "nameTaken",
            Self::Uncertain => "uncertain",
            Self::ReplacedFile => "replacedFile",
            Self::NotEmpty => "notEmpty",
            Self::Copied => "copied",
            Self::Edited => "edited",
            Self::Deleted => "deleted",
            Self::PluginFile => "pluginFile",
            Self::RootReadOnly => "rootReadOnly",
            Self::RootGone => "rootGone",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LeftOut {
    /// Where the item is, or was last.
    pub(crate) path: VfsPath,
    /// Where it would go back to.
    pub(crate) to: Option<VfsPath>,
    pub(crate) reason: Reason,
}

/// The same item is named once, by the last thing the job did with it.
#[derive(Debug, Default)]
pub(crate) struct LeftList {
    /// The first of them, at most [`Self::MAX_SHOWN`].
    pub(super) shown: Vec<LeftOut>,
    paths: HashSet<VfsPath>,
    /// Folders that hold one of them, at any depth.
    above: HashSet<VfsPath>,
    may_go_later: bool,
}

impl LeftList {
    /// `MAX_LEFT_OUT` of the contract (`tests/limits.rs` keeps them equal).
    pub(crate) const MAX_SHOWN: usize = 1000;

    pub(super) fn add(&mut self, left: LeftOut) {
        if !self.paths.insert(left.path.clone()) {
            return;
        }
        self.may_go_later |= left.reason.may_go_later();
        let mut above = left.path.parent();
        while let Some(folder) = above.take_if(|folder| self.above.insert(folder.clone())) {
            above = folder.parent();
        }
        if self.shown.len() < Self::MAX_SHOWN {
            self.shown.push(left);
        }
    }

    pub(super) fn count(&self) -> usize {
        self.paths.len()
    }

    /// Whether one of them may go back once its place or the item itself allows it.
    pub(super) fn may_go_later(&self) -> bool {
        self.may_go_later
    }

    /// Whether something in the folder is named already.
    pub(super) fn has_in(&self, folder: &VfsPath) -> bool {
        self.above.contains(folder)
    }
}
