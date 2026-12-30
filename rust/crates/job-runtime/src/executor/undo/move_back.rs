//! Prepares the way back of a moved or renamed item. The step window runs it once its guard holds.

use fdash_domain::{
    DomainError, DomainErrorCode, Entry, EntryKind, StepEnding, StepIntent, StepRef, UndoGuard,
    VfsPath,
};

use super::Left;
use crate::executor::conflict_resolver::Taking;
use crate::executor::earlier_attempts::Begun;
use crate::executor::execution_state::ExecutionState;
use crate::executor::item_steps::may_hold_items;
use crate::executor::resumed_step::{Remaining, remaining_of};
use crate::executor::same_contents::{Comparison, compare_contents};
use crate::executor::started_step::StepPaths;
use crate::executor::step_window::{PlacedTarget, PreparedStep, StepAction, Tally};

impl ExecutionState<'_> {
    pub(super) fn move_back(
        &mut self,
        index: usize,
        from: &VfsPath,
        to: &VfsPath,
        guard: &UndoGuard,
    ) -> Result<(), DomainError> {
        self.settle(from)?;
        self.settle(to)?;
        let mut source = self.stat(from);
        self.settle_items_in(&mut source)?;
        let step_ref = StepRef::new(index, &[]);
        let paths = StepPaths::between(from, to);
        let mut copy = None;
        if let Some(begun) = self.begun_before(&step_ref) {
            match remaining_of(self, &step_ref, begun, &source, Taking::Move) {
                Ok(Remaining::Done(ending)) => {
                    self.end_begun(index, paths, begun.intent, ending);
                    return Ok(());
                }
                Ok(Remaining::Compare(found)) => {
                    // The item itself, before a rename to another case of its name, is no copy.
                    let item = source.as_ref().ok();
                    let is_item = item.map(|item| self.is_other_case(item, &found));
                    if !is_item.transpose()?.unwrap_or(false) {
                        if guard.only_rename {
                            // A rename leaves no copy: the user put an equal file there.
                            self.leave_at(index, paths, Left::NameTaken);
                            return Ok(());
                        }
                        copy = Some(found);
                    }
                }
                Ok(Remaining::Other | Remaining::Into(_)) => {
                    self.leave_at(index, paths, Left::NameTaken);
                    return Ok(());
                }
                // Not done yet; what the source's lookup failed with is asked below.
                Ok(Remaining::Again) | Err(_) => {}
            }
            if !guard.only_rename {
                // Its copy, or the temporary file of one, changed the folder.
                self.changed_before(&[to]);
            }
        }
        let source = match source {
            Err(error) if error.code == DomainErrorCode::NotFound => {
                self.leave_at(index, paths, Left::Gone);
                return Ok(());
            }
            Err(error) => {
                let started = self.start_step(index, &step_ref, Some(from), None);
                self.fail_step(&started, paths, &error);
                return Err(error);
            }
            Ok(source) => source,
        };
        if let Some(copy) = &copy
            && compare_contents(self.input, &source, copy)? != Comparison::Same
        {
            self.leave_at(index, paths, Left::NameTaken);
            return Ok(());
        }
        self.add_step_back(index, source, to, copy, guard)
    }

    fn add_step_back(
        &mut self,
        index: usize,
        source: Entry,
        to: &VfsPath,
        copy: Option<Entry>,
        guard: &UndoGuard,
    ) -> Result<(), DomainError> {
        let is_finish = copy.is_some();
        let action = if let Some(copy) = copy {
            StepAction::Finish {
                copy,
                replaced: false,
            }
        } else if guard.only_rename || source.kind == EntryKind::Directory {
            StepAction::Rename
        } else if self.input.roots.same_device(&source.path, to) {
            StepAction::Move
        } else {
            StepAction::Copy
        };
        let goes_alone = may_hold_items(&source);
        let step = PreparedStep {
            operation_index: index,
            step_ref: StepRef::new(index, &[]),
            removes_source: action != StepAction::Rename,
            source,
            target: PlacedTarget {
                to: to.clone(),
                asked: to.clone(),
                overwrite: is_finish,
            },
            replaced: None,
            tally: Tally::default(),
            action,
        };
        self.add_whole_step(step, goes_alone)
    }

    /// An earlier attempt did the step and could not say so.
    fn end_begun(
        &mut self,
        index: usize,
        paths: StepPaths<'_>,
        intent: &StepIntent,
        ending: Option<StepEnding>,
    ) {
        let started = self.start_step(index, &StepRef::new(index, &[]), paths.source, None);
        let bytes = match ending {
            Some(StepEnding::Copied) => intent.source.size.unwrap_or(0),
            _ => 0,
        };
        if let (Some(from), Some(to)) = (paths.source, paths.target) {
            self.changed_before(&[from, to]);
            self.changed_folders.moved(from, to);
        }
        self.finish_step(&started, paths.ending(ending).done_before(), bytes);
    }

    /// Whether an earlier attempt began the operation and did not report its end.
    pub(super) fn has_begun(&self, index: usize) -> bool {
        let begun: Option<Begun<'_>> = self.begun_before(&StepRef::new(index, &[]));
        begun.is_some()
    }
}
