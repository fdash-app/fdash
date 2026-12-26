//! Asks the guard of an operation, right before it changes anything (ADR-0055).

use fdash_domain::{
    DomainError, DomainErrorCode, Entry, EntryKind, ItemMark, PlanUndo, Recognition, UndoGuard,
    VfsPath,
};

use super::Left;
use crate::executor::execution_state::ExecutionState;
use crate::executor::scanner::look_up;
use crate::executor::step_window::{PreparedStep, StepAction};

impl<'a> ExecutionState<'a> {
    fn undo(&self) -> Option<&'a PlanUndo> {
        self.input.plan.undo.as_ref()
    }

    /// Why the prepared step of an undo must not run now, and `None` when it may or belongs to another job. The folders it
    /// changes are remembered then.
    pub(in crate::executor) fn refuses(
        &mut self,
        step: &PreparedStep,
    ) -> Result<Option<Left>, DomainError> {
        let Some(undo) = self.undo() else {
            return Ok(None);
        };
        let Some(guard) = undo.guards.get(step.operation_index) else {
            return Ok(Some(Left::Uncertain));
        };
        let (from, to) = (&step.source.path, &step.target.to);
        let Some(item) = self.look(from)? else {
            return Ok(Some(Left::Gone));
        };
        // Another undo does not take such a folder further, because nothing knows it.
        let is_on_the_way = guard.mark.is_none() && item.kind == EntryKind::Directory;
        let why = |left| if is_on_the_way { Left::OnTheWay } else { left };
        if let Some(left) = self.is_other(guard, &item) {
            return Ok(Some(why(left)));
        }
        // The copy of an earlier attempt stands there, compared before.
        if !matches!(step.action, StepAction::Finish { .. }) {
            let there = self.look(to)?;
            if let Some(there) = there
                && !self.is_other_case(&item, &there)?
            {
                return Ok(Some(Left::NameTaken));
            }
        }
        if item.kind == EntryKind::Directory && self.has_newer(from, &item, guard.until)? {
            return Ok(Some(why(Left::NewInFolder)));
        }
        self.touch_parents(&[from, to]);
        Ok(None)
    }

    /// Whether `item` is not what the job left there, or not certainly where that matters.
    pub(super) fn is_other(&self, guard: &UndoGuard, item: &Entry) -> Option<Left> {
        let is_folder = item.kind == EntryKind::Directory;
        match &guard.mark {
            // The plan has no mark of a folder that this undo makes.
            None => {
                let made = self.changed_folders.mark_of_made(&item.path);
                let is_own = made.is_some_and(|made| is_folder && made.is_marked_item(item));
                (!is_own).then_some(Left::Uncertain)
            }
            Some(mark) => match mark.recognise(item) {
                Recognition::Other => Some(Left::Changed),
                Recognition::Likely if is_folder => Some(Left::Uncertain),
                Recognition::Likely | Recognition::Certain => None,
            },
        }
    }

    /// Whether what has the old name is the item itself, which only changes the case of its name.
    pub(super) fn is_other_case(&self, item: &Entry, there: &Entry) -> Result<bool, DomainError> {
        let is_renamed_in_place =
            item.path.parent() == there.path.parent() && item.path != there.path;
        Ok(is_renamed_in_place && self.is_one_item(item, there)?)
    }

    pub(super) fn look(&self, path: &VfsPath) -> Result<Option<Entry>, DomainError> {
        match self.stat(path) {
            Err(error) if error.code == DomainErrorCode::NotFound => Ok(None),
            found => found.map(Some),
        }
    }

    /// Whether anything in the folder, or the folder itself, changed after `until` by another hand. Links are not
    /// followed.
    fn has_newer(
        &self,
        path: &VfsPath,
        folder: &Entry,
        until: Option<i64>,
    ) -> Result<bool, DomainError> {
        self.check_cancelled()?;
        let is_newer = |item: &ItemMark| self.undo().is_none_or(|it| it.is_newer(item, until));
        let before = self.changed_folders.was_newer(path, folder, is_newer);
        let folder_is_newer = before.unwrap_or_else(|| is_newer(&ItemMark::of(folder)));
        if folder_is_newer {
            return Ok(true);
        }
        for child in self.list(path)? {
            if child.kind != EntryKind::Directory {
                // A listing does not tell which file it is.
                if is_newer(&ItemMark::of(&child))
                    && is_newer(&ItemMark::of(&self.stat(&child.path)?))
                {
                    return Ok(true);
                }
                continue;
            }
            let path = child.path.clone();
            let entry = look_up(self, &path, Some(child))?;
            if entry.kind != EntryKind::Directory || self.has_newer(&path, &entry, until)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// As [`Self::touch_parents`], for what an earlier attempt changed: the times of the folders say nothing now.
    pub(super) fn changed_before(&mut self, items: &[&VfsPath]) {
        for folder in items.iter().filter_map(|item| item.parent()) {
            self.changed_folders.changed_before(folder);
        }
    }

    /// Call it right before the undo changes something in the folders of `items`, whose times change by that.
    pub(super) fn touch_parents(&mut self, items: &[&VfsPath]) {
        for folder in items.iter().filter_map(|item| item.parent()) {
            if self.changed_folders.is_known(&folder) {
                continue;
            }
            // One that cannot be looked at tells nothing; the step says what is wrong with it.
            let before = self.stat(&folder).ok();
            let before = before.as_ref().map(ItemMark::of);
            self.changed_folders.touched(folder, before);
        }
    }
}
