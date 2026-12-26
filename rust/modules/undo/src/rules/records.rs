//! What a job recorded, by its operations.

use std::collections::BTreeMap;

use fdash_application::ports::StepRecords;
use fdash_domain::{
    EntryKind, FolderChange, IntendedStep, ItemMark, JobStep, StepEnding, StepIntent, VfsPath,
};

#[derive(Debug, Default)]
pub(super) struct OfOperation {
    pub(super) done: Vec<(JobStep, Option<StepIntent>)>,
    pub(super) begun: Vec<IntendedStep>,
    /// Folders the operation removed, parents before what was in them.
    pub(super) removed: Vec<VfsPath>,
    /// Folders the operation made, what is in them before their parents.
    pub(super) made: Vec<(VfsPath, ItemMark)>,
}

impl OfOperation {
    /// Whether the operation did anything.
    pub(super) fn has_done(&self) -> bool {
        !self.done.is_empty()
    }
}

#[derive(Debug, Default)]
pub(super) struct Records(BTreeMap<usize, OfOperation>);

impl Records {
    pub(super) fn new(records: StepRecords) -> Self {
        let mut by_operation = Self::default();
        for (step, intent) in records.done {
            let operation = by_operation.0.entry(step.operation_index).or_default();
            operation.done.push((step, intent));
        }
        for step in records.begun {
            let operation = by_operation.0.entry(step.operation_index).or_default();
            operation.begun.push(step);
        }
        for folder in records.folders {
            let operation = by_operation.0.entry(folder.operation_index).or_default();
            match folder.change {
                FolderChange::Removed => operation.removed.push(folder.path),
                FolderChange::Made(mark) => operation.made.push((folder.path, mark)),
            }
        }
        for operation in by_operation.0.values_mut() {
            let depth = |path: &VfsPath| path.segments().len();
            operation.removed.sort_by_key(depth);
            operation
                .made
                .sort_by_key(|(path, _)| std::cmp::Reverse(depth(path)));
        }
        by_operation
    }

    /// The first operation that moved a folder in one go, or may have.
    pub(super) fn first_folder(&self) -> Option<usize> {
        let is_folder = |mark: &ItemMark| mark.kind == EntryKind::Directory;
        let mut operations = self.0.iter();
        let found = operations.find(|(_, of)| {
            of.begun.iter().any(|step| is_folder(&step.intent.source))
                || of.done.iter().any(|(step, intent)| {
                    let intent = intent.as_ref();
                    step.ending != Some(StepEnding::Walked)
                        && intent.is_some_and(|intent| is_folder(&intent.source))
                })
        });
        found.map(|(index, _)| *index)
    }

    /// Every place the job took something from or put something at.
    pub(super) fn places(&self) -> impl Iterator<Item = &VfsPath> {
        self.0.values().flat_map(|operation| {
            let done = operation.done.iter().map(|(step, _)| step);
            let done = done.flat_map(|step| [step.source.as_ref(), step.target.as_ref()]);
            let begun = operation.begun.iter();
            let begun = begun.flat_map(|step| [&step.source, &step.target]);
            let made = operation.made.iter().map(|(path, _)| path);
            let folders = operation.removed.iter().chain(made);
            done.flatten().chain(begun).chain(folders)
        })
    }

    pub(super) fn take(&mut self, index: usize) -> OfOperation {
        self.0.remove(&index).unwrap_or_default()
    }
}
