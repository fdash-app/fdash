//! Runs the steps on files in groups.

use std::collections::HashSet;
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use fdash_domain::{
    DomainError, Entry, IntendedStep, RootKey, StepEnding, StepIntent, StepRef, VfsPath,
    loose_name_key,
};

use super::execution_state::{ExecutionState, not_recorded};
use super::item_steps::run_action;
use super::started_step::{SkipReason, StartedStep, StepPaths};
use super::types::WhenCancelled;
use super::undo::Left;

/// How a step ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StepEnd {
    /// In one go.
    Renamed,
    /// A move then still has to remove its source.
    Copied,
    /// The target cannot hold the item (the step has warned about it), so it stays.
    Kept,
}

/// Whether anything of a folder stayed in place: then its source must not be removed.
#[derive(Debug, Clone, Default)]
pub(super) struct Tally(Arc<AtomicBool>);

impl Tally {
    pub(super) fn set_partly(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(super) fn is_partly(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Where a step puts its item: the name asked for and, after conflicts, the one it gets.
#[derive(Debug, Clone)]
pub(super) struct PlacedTarget {
    pub(super) to: VfsPath,
    pub(super) asked: VfsPath,
    pub(super) overwrite: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum StepAction {
    /// A copy, or a move across devices.
    Copy,
    /// A move on one device; it copies where the rename does not lead.
    Move,
    /// A rename in its folder.
    Rename,
    /// An earlier attempt made this copy, whose contents are those of the source: only the source is
    /// left to remove. `replaced`: that attempt put it in the place of another file.
    Finish { copy: Entry, replaced: bool },
}

/// A step on one file or link, with everything decided, ready to run.
#[derive(Debug, Clone)]
pub(super) struct PreparedStep {
    pub(super) operation_index: usize,
    pub(super) step_ref: StepRef,
    pub(super) source: Entry,
    pub(super) target: PlacedTarget,
    /// What the step replaces at the target.
    pub(super) replaced: Option<Entry>,
    /// The folder the step belongs to.
    pub(super) tally: Tally,
    pub(super) action: StepAction,
    /// Whether the source goes once the copy is on disk.
    pub(super) removes_source: bool,
}

impl PreparedStep {
    /// What is recorded of the step at `now`, before it runs, when `source` is what it takes.
    fn intended(&self, source: &Entry, now: i64) -> IntendedStep {
        IntendedStep {
            operation_index: self.operation_index,
            step_ref: self.step_ref.clone(),
            source: self.source.path.clone(),
            target: self.target.to.clone(),
            intent: StepIntent {
                replaced: self.replaces_another(),
                ..StepIntent::new(source, self.replaced.as_ref(), now)
            },
        }
    }

    /// Whether another item is lost by it, which the item itself under another case of its name is not.
    fn replaces_another(&self) -> bool {
        match self.action {
            StepAction::Finish { replaced, .. } => replaced,
            _ => self.target.overwrite,
        }
    }

    fn paths(&self) -> StepPaths<'_> {
        StepPaths::between(&self.source.path, &self.target.to)
    }
}

/// A move that copied, whose source still has to go.
#[derive(Debug)]
struct CopiedStep {
    step: PreparedStep,
    started: StartedStep,
    /// Known in an undo only.
    own_copy: Option<Entry>,
}

/// Steps recorded and synced together: few enough that a stop loses little time over them.
const MAX_STEPS: usize = 64;
pub(super) const GROUP_BYTES: u64 = 8 * 1024 * 1024;

/// File steps that wait to run in order, in groups. A step must be recorded before it changes
/// anything, and a moved file must be on disk before its source goes (brief 7.4, 7.5): done for a
/// group at once, both cost little even for many small files. Whoever does anything else to the files
/// (a folder, another kind of operation, a question to the user) runs the waiting steps first.
#[derive(Debug, Default)]
pub(super) struct StepWindow {
    steps: Vec<PreparedStep>,
    bytes: u64,
    /// Names of the sources and targets of the waiting steps.
    touched: HashSet<String>,
    /// Whether the group that runs now is recorded.
    is_recorded: bool,
}

impl StepWindow {
    pub(super) fn is_waiting(&self) -> bool {
        !self.steps.is_empty()
    }
}

impl ExecutionState<'_> {
    pub(super) fn add_step(&mut self, step: PreparedStep) -> Result<(), DomainError> {
        let window = &mut self.window;
        window.bytes = window.bytes.saturating_add(step.source.size.unwrap_or(0));
        window.touched.insert(touch_key(&step.source.path));
        window.touched.insert(touch_key(&step.target.to));
        window.steps.push(step);
        if window.steps.len() >= MAX_STEPS || window.bytes >= GROUP_BYTES {
            return self.run_steps();
        }
        Ok(())
    }

    /// Runs the waiting steps when one of them may change `path`, so a lookup sees the result. Call it
    /// for the source, and for the target once its name is final.
    pub(super) fn settle(&mut self, path: &VfsPath) -> Result<(), DomainError> {
        if self.window.is_waiting() && self.window.touched.contains(&touch_key(path)) {
            return self.run_steps();
        }
        Ok(())
    }

    /// Runs the waiting steps. The first failure or a cancellation stops them; files already copied
    /// are still finished, so a stopped move leaves each file in one place only.
    pub(super) fn run_steps(&mut self) -> Result<(), DomainError> {
        let StepWindow { steps, .. } = mem::take(&mut self.window);
        if steps.is_empty() {
            return Ok(());
        }
        let now = self.input.clock.now();
        let intended: Vec<_> = steps
            .iter()
            .map(|step| step.intended(&step.source, now))
            .collect();
        self.window.is_recorded = self.intend(&intended)?;
        let mut copied = Vec::new();
        let ran = steps
            .into_iter()
            .try_for_each(|step| self.run_step(step, &mut copied));
        let finished = self.finish_copied(&copied);
        ran.and(finished)
    }

    fn run_step(
        &mut self,
        step: PreparedStep,
        copied: &mut Vec<CopiedStep>,
    ) -> Result<(), DomainError> {
        self.check_cancelled()?;
        let started = self.start_step(
            step.operation_index,
            &step.step_ref,
            Some(&step.source.path),
            Some(&step.target.to),
        );
        let acted = match self.refuses(&step) {
            Ok(None) => run_action(self, &step, started.partial.as_ref()),
            Ok(Some(left)) => {
                self.leave(&started, step.paths(), left);
                return Ok(());
            }
            Err(error) => Err(error),
        };
        match acted {
            Err(error) => return self.fail_or_leave(&step, &started, error),
            Ok(StepEnd::Copied) if step.removes_source => {
                let own_copy = self.own_copy(&step);
                copied.push(CopiedStep {
                    step,
                    started,
                    own_copy,
                });
            }
            Ok(end) => self.end_step(&step, &started, end, None),
        }
        Ok(())
    }

    /// Ends a step whose item could not go. In an undo that is no failure when something came in between.
    fn fail_or_leave(
        &mut self,
        step: &PreparedStep,
        started: &StartedStep,
        error: DomainError,
    ) -> Result<(), DomainError> {
        let left = Left::of(&error).filter(|_| self.input.plan.undo.is_some());
        if let Some(left) = left {
            self.leave(started, step.paths(), left);
            return Ok(());
        }
        self.fail_step(started, step.paths(), &error);
        Err(error)
    }

    /// Records a step again whose source turned out to have changed since it was recorded, so that a
    /// resumed job recognises what the step puts at the target. Call it before that. The record of the old source
    /// never stays for the new one: when that cannot be stored, the step fails, in a first attempt too.
    pub(super) fn amend(&self, step: &PreparedStep, source: &Entry) -> Result<(), DomainError> {
        let is_recorded = self.intend(&[step.intended(source, self.input.clock.now())])?;
        if self.window.is_recorded && !is_recorded {
            return Err(not_recorded());
        }
        Ok(())
    }

    fn finish_copied(&mut self, copied: &[CopiedStep]) -> Result<(), DomainError> {
        if copied.is_empty() {
            return Ok(());
        }
        self.sync_targets(copied)?;
        self.record_copied(copied);
        let mut result = Ok(());
        for CopiedStep {
            step,
            started,
            own_copy,
        } in copied
        {
            let compared = match &step.action {
                StepAction::Finish { copy, .. } => Some((&step.source, copy)),
                _ => None,
            };
            let removed = self.remove_copied_source(&step.source, &step.target.to, compared);
            match removed {
                Ok(made) => self.end_step(step, started, StepEnd::Copied, Some(&made)),
                Err(error) => {
                    self.end_copy(step, own_copy.as_ref(), &error);
                    let ended = self.fail_or_leave(step, started, error);
                    result = result.and(ended);
                }
            }
        }
        result
    }

    /// Where the target held an item that looked like the source, finding one there after the source
    /// is gone would prove nothing; where a new file under the source's name could not be told from it
    /// (a weak proof, judged now, just before the source goes), it would be moved over the copy. So that the
    /// copy is made is recorded first, for the group at once. After a cancel too, because the sources
    /// still go.
    fn record_copied(&self, copied: &[CopiedStep]) {
        let now = self.input.clock.now();
        let mut unproven: Vec<_> = copied
            .iter()
            .map(|CopiedStep { step, .. }| step.intended(&step.source, now))
            .filter(|step| step.intent.lookalike || step.intent.proof.is_weak())
            .collect();
        for step in &mut unproven {
            step.intent.copied = true;
        }
        if !unproven.is_empty() {
            let reporter = self.input.reporter;
            reporter.steps_intended(&unproven, WhenCancelled::WaitOn);
        }
    }

    /// `made`: the copy of a move.
    fn end_step(
        &mut self,
        step: &PreparedStep,
        started: &StartedStep,
        end: StepEnd,
        made: Option<&Entry>,
    ) {
        let (bytes, ending) = match end {
            StepEnd::Kept => {
                step.tally.set_partly();
                self.skip_step(started, step.paths(), SkipReason::Kept);
                self.progress.add_items(1);
                return;
            }
            StepEnd::Copied => (step.source.size.unwrap_or(0), StepEnding::Copied),
            StepEnd::Renamed => (0, StepEnding::Renamed),
        };
        self.changed_folders
            .moved(&step.source.path, &step.target.to);
        let paths = step.paths().ending(ending).made(made);
        self.finish_step(started, paths, bytes);
    }

    /// One request per root, so a disk can write the files of a group together.
    fn sync_targets(&self, copied: &[CopiedStep]) -> Result<(), DomainError> {
        let mut by_root: Vec<(&RootKey, Vec<VfsPath>)> = Vec::new();
        for CopiedStep { step, .. } in copied {
            let target = &step.target.to;
            let known = by_root
                .iter_mut()
                .find(|(key, _)| *key == target.root_key());
            match known {
                Some((_, paths)) => paths.push(target.clone()),
                None => by_root.push((target.root_key(), vec![target.clone()])),
            }
        }
        for (_, paths) in by_root {
            if let Some(first) = paths.first() {
                self.provider(first)?.sync(&paths)?;
            }
        }
        Ok(())
    }
}

/// Equal for any two paths that may be one: case and Unicode composition ignored, and the folder left
/// out, because links and overlapping roots give one folder several paths.
fn touch_key(path: &VfsPath) -> String {
    path.name().map_or_default(loose_name_key)
}
