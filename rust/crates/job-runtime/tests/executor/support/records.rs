//! What a finished job recorded, and the plan that takes it back, made of nothing else (ADR-0055).

use std::collections::HashSet;
use std::sync::Arc;

use fdash_application::ports::{BlockingRoots, BlockingVfs};
use fdash_domain::{
    ConflictPolicy, EntryKind, FolderChange, IntendedStep, JobFolder, JobId, JobStep,
    JobStepStatus, Operation, Plan, PlanUndo, StepEnding, StepIntent, UndoGuard, VfsPath,
};
use sha2::{Digest as _, Sha256};

use super::killable_job::KillableJob;
use super::place::Place;
use super::plan_run::plan_of;

pub(crate) fn provider(roots: &dyn BlockingRoots, path: &VfsPath) -> Arc<dyn BlockingVfs> {
    roots.provider(path.root_id()).unwrap()
}

pub(crate) struct Records {
    pub(crate) operations: Vec<Operation>,
    pub(crate) steps: Vec<(JobStep, Option<StepIntent>)>,
    pub(crate) folders: Vec<JobFolder>,
}

/// A step that no worker could report, when what it recorded before shows that its item went to the target. The
/// next worker does not meet it again when it was in a folder: nothing is left there.
fn landed(roots: &dyn BlockingRoots, step: IntendedStep) -> Option<(JobStep, Option<StepIntent>)> {
    if provider(roots, &step.source).stat(&step.source).is_ok() {
        return None;
    }
    let found = provider(roots, &step.target).stat(&step.target).ok()?;
    if found.kind == EntryKind::Directory || !step.intent.has_landed(Some(&found), None) {
        return None;
    }
    let ending = if step.intent.was_renamed(&found, None) {
        StepEnding::Renamed
    } else {
        StepEnding::Copied
    };
    let ended = JobStep {
        seq: 0,
        operation_index: step.operation_index,
        step_ref: step.step_ref,
        source: Some(step.source),
        target: Some(step.target),
        status: JobStepStatus::Done,
        bytes: 0,
        error_code: None,
        ending: Some(ending),
        made: None,
        ended_at: None,
    };
    Some((ended, Some(step.intent)))
}

impl Records {
    pub(crate) fn of(place: &dyn Place, job: &KillableJob, operations: &[Operation]) -> Self {
        let roots = place.roots();
        let begun = job.begun_steps().into_iter();
        let begun = begun.filter_map(|step| landed(&*roots, step));
        Self {
            operations: operations.to_vec(),
            steps: job.ended_steps().into_iter().chain(begun).collect(),
            folders: job.folders(),
        }
    }

    /// Places whose first item was replaced for good.
    pub(crate) fn lost(&self) -> Vec<String> {
        let steps = self.steps.iter();
        let replaced = steps.filter(|(_, intent)| intent.as_ref().is_some_and(|it| it.replaced));
        replaced
            .filter_map(|(step, _)| step.target.as_ref().map(ToString::to_string))
            .collect()
    }
}

/// An undo in the making.
#[derive(Default)]
struct Building {
    operations: Vec<Operation>,
    guards: Vec<UndoGuard>,
    /// When the job ended: nobody else worked before that.
    until: i64,
    /// Folders the undo makes itself.
    made: HashSet<VfsPath>,
    /// Files it copies back from another disk, which are new ones there.
    copied: HashSet<VfsPath>,
}

impl Building {
    fn add(&mut self, operation: Operation, guard: UndoGuard) {
        self.operations.push(operation);
        let until = Some(self.until);
        self.guards.push(UndoGuard { until, ..guard });
    }

    fn step(&mut self, operation: &Operation, step: &JobStep, intent: Option<&StepIntent>) {
        // The records of folders tell what these did.
        let is_of_folder = matches!(
            operation,
            Operation::Mkdir { .. } | Operation::Delete { .. }
        );
        if is_of_folder || step.ending == Some(StepEnding::Walked) {
            return;
        }
        let target = step.target.clone().expect("it left something");
        let intent = intent.expect("what it took is kept");
        let mut mark = step.made.clone().unwrap_or_else(|| intent.source.clone());
        let is_copied = step.ending == Some(StepEnding::Copied);
        if self.copied.remove(&target) || is_copied && step.made.is_none() {
            (mark.identity, mark.born) = (None, None);
        }
        if let Operation::WriteFile { content, .. } = operation {
            let guard = UndoGuard {
                mark: Some(mark),
                content: Some(Sha256::digest(content.as_bytes()).into()),
                ..UndoGuard::default()
            };
            return self.add(Operation::Delete { path: target }, guard);
        }
        let to = step.source.clone().expect("it took something");
        if is_copied {
            self.copied.insert(to.clone());
        }
        let is_own = mark.kind == EntryKind::Directory && self.made.remove(&target);
        if is_own {
            self.made.insert(to.clone());
        }
        let back = Operation::Move { from: target, to };
        let guard = UndoGuard {
            mark: (!is_own).then_some(mark),
            only_rename: !is_copied,
            ..UndoGuard::default()
        };
        self.add(back, guard);
    }
}

impl Records {
    /// The plan of an undo of a job that ended at `finished_at`: what fdash builds when nothing changed since.
    pub(crate) fn undo_plan(&self, finished_at: i64) -> Plan {
        let mut building = Building {
            until: finished_at,
            ..Building::default()
        };
        for (index, operation) in self.operations.iter().enumerate().rev() {
            let folders = self.folders.iter();
            let mut folders: Vec<_> = folders
                .filter(|folder| folder.operation_index == index)
                .collect();
            folders.sort_by_key(|folder| folder.path.to_string());
            for folder in &folders {
                if folder.change == FolderChange::Removed {
                    building.made.insert(folder.path.clone());
                    let path = folder.path.clone();
                    building.add(Operation::Mkdir { path }, UndoGuard::default());
                }
            }
            for (step, intent) in &self.steps {
                if step.operation_index == index && step.status == JobStepStatus::Done {
                    building.step(operation, step, intent.as_ref());
                }
            }
            for folder in folders.iter().rev() {
                if let FolderChange::Made(mark) = &folder.change {
                    let mark = (!building.made.contains(&folder.path)).then(|| mark.clone());
                    let path = folder.path.clone();
                    let guard = UndoGuard {
                        mark,
                        ..UndoGuard::default()
                    };
                    building.add(Operation::Delete { path }, guard);
                }
            }
        }
        Plan {
            undo: Some(PlanUndo {
                job_id: JobId::parse("job-1").unwrap(),
                is_partial: false,
                guards: building.guards,
                own: Vec::new(),
            }),
            ..plan_of(building.operations, ConflictPolicy::Skip)
        }
    }
}
