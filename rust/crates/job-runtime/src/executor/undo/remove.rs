//! Removes what the job made, and makes the folders again that it removed.

use fdash_domain::{
    DomainError, Entry, EntryKind, IntendedStep, ItemMark, Recognition, StepIntent, StepRef,
    UndoGuard, VfsPath,
};

use super::Left;
use super::set_aside::SetAside;
use crate::executor::execution_state::ExecutionState;
use crate::executor::started_step::{SkipReason, StepPaths};

impl ExecutionState<'_> {
    /// Removes one file, or one empty folder: never anything in it. What is gone already needs nothing.
    pub(super) fn remove_made(
        &mut self,
        index: usize,
        path: &VfsPath,
        guard: &UndoGuard,
    ) -> Result<(), DomainError> {
        let step_ref = StepRef::new(index, &[]);
        let begun = self.begun_before(&step_ref);
        let was_begun = begun.is_some();
        let item = self.look(path)?;
        let is_file = |item: &Entry| item.kind != EntryKind::Directory;
        let aside = begun.map(|begun| begun.target.clone());
        let aside = aside.filter(|aside| aside != path).or_else(|| {
            let file = item.as_ref().filter(|item| is_file(item))?;
            self.aside(index, &file.path)
        });
        if let Some(item) = &item {
            self.intend_at(index, path, aside.as_ref().unwrap_or(path), item)?;
        } else if was_begun {
            // It went by an earlier attempt that could not say so.
            self.changed_before(&[path]);
        }
        let started = self.start_step(index, &step_ref, Some(path), None);
        let removed = self.remove_checked(path, (item.is_some(), was_begun), aside.as_ref(), guard);
        let left = removed.or_else(|error| Left::of(&error).map(Some).ok_or(error));
        let paths = StepPaths::only_source(path);
        if let Some(left) = left.inspect_err(|error| self.fail_step(&started, paths, error))? {
            let kept = aside.as_ref().filter(|_| left == Left::KeptAside);
            self.leave(&started, StepPaths::only_source(kept.unwrap_or(path)), left);
            return Ok(());
        }
        if item.is_some() || was_begun {
            self.note_removed(index, path, guard);
        }
        self.finish_step(&started, paths, 0);
        Ok(())
    }

    /// Looks and removes in one go: nothing may come between the two that takes time.
    fn remove_checked(
        &mut self,
        path: &VfsPath,
        (is_there, was_begun): (bool, bool),
        aside: Option<&VfsPath>,
        guard: &UndoGuard,
    ) -> Result<Option<Left>, DomainError> {
        if is_there {
            self.touch_parents(&[path]);
        }
        // An earlier attempt may have ended while the file had its other name. Before the first one it is somebody else's.
        if let Some(aside) = aside
            && was_begun
            && self.look(aside)?.is_some()
        {
            match self.end_aside(path, aside, guard)? {
                SetAside::Removed => return Ok(None),
                SetAside::Back(left) => return Ok(Some(left)),
                SetAside::Kept => return Ok(Some(Left::KeptAside)),
            }
        }
        let Some(item) = self.look(path)? else {
            return Ok(None);
        };
        if let Some(left) = self.is_other(guard, &item) {
            return Ok(Some(left));
        }
        let made = || self.changed_folders.mark_of_made(path);
        let mark = guard.mark.as_ref().or_else(made);
        // Taking an item back loses nothing when it was the wrong one; removing it does.
        if mark.is_none_or(|mark| mark.recognise_to_remove(&item) != Recognition::Certain) {
            return Ok(Some(Left::Uncertain));
        }
        if item.kind == EntryKind::Directory {
            if !self.list(path)?.is_empty() {
                return Ok(Some(Left::NotEmpty));
            }
            self.provider(path)?.remove(path, false)?;
            return Ok(None);
        }
        match aside.filter(|_| guard.content.is_some()) {
            Some(aside) => self.remove_by_way_of(aside, &item, guard),
            None => Ok(Some(Left::Uncertain)),
        }
    }

    fn note_removed(&mut self, index: usize, path: &VfsPath, guard: &UndoGuard) {
        let mark = guard.mark.as_ref();
        if mark.is_none_or(|mark| mark.kind == EntryKind::Directory) {
            // So an undo of this undo can make it again.
            self.folder_removed(index, path);
            self.changed_folders.removed(path);
        }
    }

    /// Makes a folder again that the job removed. One that somebody else made meanwhile is as good, but not this undo's own, and
    /// that may be so too for one that is there when an earlier attempt had begun: only a folder that was looked at right
    /// after the call that made it is known as this undo's.
    pub(super) fn make_folder_again(
        &mut self,
        index: usize,
        path: &VfsPath,
    ) -> Result<(), DomainError> {
        let step_ref = StepRef::new(index, &[]);
        let paths = StepPaths::only_target(path);
        let existing = self.look(path)?;
        let is_folder = |entry: &Entry| entry.kind == EntryKind::Directory;
        if existing.as_ref().is_some_and(is_folder) && !self.has_begun(index) {
            let started = self.start_step(index, &step_ref, Some(path), None);
            self.skip_step(&started, paths, SkipReason::Chosen);
            self.progress.add_items(1);
            return Ok(());
        }
        if existing.as_ref().is_some_and(|entry| !is_folder(entry)) {
            self.leave_at(index, paths, Left::NameTaken);
            return Ok(());
        }
        if existing.is_some() {
            self.changed_before(&[path]);
        } else {
            self.touch_parents(&[path]);
            let parent = path.parent().map(|parent| self.look(&parent)).transpose()?;
            let Some(parent) = parent.flatten() else {
                self.leave_at(index, paths, Left::Gone);
                return Ok(());
            };
            // The folder has no mark yet; the record says that nothing had its name.
            self.intend_at(index, path, path, &parent)?;
        }
        let started = self.start_step(index, &step_ref, Some(path), None);
        let mut folder = None;
        if existing.is_none() {
            let made = self.provider(path)?.mkdir(path, None);
            let left = made.map_or_else(
                |error| Left::of(&error).map(Some).ok_or(error),
                |()| Ok(None),
            );
            if let Some(left) = left.inspect_err(|error| self.fail_step(&started, paths, error))? {
                self.leave(&started, paths, left);
                return Ok(());
            }
            folder = self.folder_made(index, path);
        }
        if let Some(folder) = &folder {
            self.changed_folders.made(path, ItemMark::of(folder));
        }
        self.finish_step(&started, paths.made(folder.as_ref()), 0);
        Ok(())
    }

    /// Records that the operation begins, so that a resumed undo knows what it did itself. `target`: the other name that a
    /// file has before it is removed, so that the undo's retry finds it too.
    fn intend_at(
        &self,
        index: usize,
        path: &VfsPath,
        target: &VfsPath,
        item: &Entry,
    ) -> Result<(), DomainError> {
        self.intend(&[IntendedStep {
            operation_index: index,
            step_ref: StepRef::new(index, &[]),
            source: path.clone(),
            target: target.clone(),
            intent: StepIntent::of_folder(item),
        }])?;
        Ok(())
    }
}
