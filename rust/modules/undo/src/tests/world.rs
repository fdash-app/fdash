//! Jobs on roots in memory: run as a worker runs them, recorded as the server records them, and taken back.

use std::collections::{BTreeSet, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, Mutex};

use fdash_application::ports::{
    BlockingRoots as _, BlockingVfs, CancelSource, JobRepository as _, RecordedStepPageRequest,
    RenameOptions,
};
use fdash_application::testing::{
    FakeClock, InMemoryJobRepository, InMemoryRootRegistry, InMemoryVfs, TestCore, run, test_path,
};
use fdash_application::use_cases::{UseCaseDeps, UseCases};
use fdash_domain::{
    ConflictPolicy, DomainError, Job, JobId, JobStatus, JobStep, NewJob, Operation, Plan,
    PlanChoices, PlanId, PlanOrigin, UserId, UserIdentity, VfsPath, create_plan_job,
};
use fdash_job_runtime::executor::{
    ExecutionInput, ExecutionOutcome, ExecutionStatus, RecordedSteps, execute_plan,
};

use super::tree::{Tree, add_items, in_root};
use super::worker_reports::{Cut, Killed, Reporter};
use crate::rules::{Limits, UndoJob, UndoPreview};

pub(super) const MINUTE_MS: i64 = 60_000;

#[derive(Debug)]
pub(super) struct World {
    media: Arc<InMemoryVfs>,
    backup: Arc<InMemoryVfs>,
    pub(super) clock: Arc<FakeClock>,
    jobs: Arc<InMemoryJobRepository>,
    pub(super) deps: Arc<UseCaseDeps>,
    use_cases: UseCases,
}

fn job_id(id: &str) -> JobId {
    JobId::parse(id).unwrap()
}

impl World {
    pub(super) fn on(core: &TestCore) -> Self {
        let deps = core.deps();
        Self {
            media: core.media.clone(),
            backup: core.backup.clone(),
            clock: core.clock.clone(),
            jobs: core.jobs.clone(),
            use_cases: UseCases::new(deps.clone()),
            deps: Arc::new(deps),
        }
    }

    /// The root says that this disk is in it.
    pub(super) fn with_disk(self, root: &str, number: u64) -> Self {
        let roots = InMemoryRootRegistry::new([self.media.clone(), self.backup.clone()]);
        roots.put_disk(root, number);
        let deps = UseCaseDeps {
            roots: Arc::new(roots),
            ..(*self.deps).clone()
        };
        Self {
            use_cases: UseCases::new(deps.clone()),
            deps: Arc::new(deps),
            ..self
        }
    }

    pub(super) fn vfs(&self, path: &VfsPath) -> &InMemoryVfs {
        if path.root_id().as_str() == "media" {
            &self.media
        } else {
            &self.backup
        }
    }

    pub(super) fn put(&self, path: &str, content: &str) {
        let path = test_path(path);
        let in_root = in_root(&path);
        self.vfs(&path).seed_file(&in_root, content.to_owned());
    }

    pub(super) fn put_folder(&self, path: &str) {
        let path = test_path(path);
        self.vfs(&path).seed_dir(&in_root(&path));
    }

    /// The user changes a file in place.
    pub(super) fn edit(&self, path: &str, content: &str) {
        let path = test_path(path);
        self.vfs(&path)
            .edit_file(&in_root(&path), content.to_owned());
    }

    pub(super) fn rename(&self, from: &str, to: &str) -> Result<(), DomainError> {
        let (from, to) = (test_path(from), test_path(to));
        BlockingVfs::rename(self.vfs(&from), &from, &to, &RenameOptions::default())
    }

    pub(super) fn remove(&self, path: &str) {
        let path = test_path(path);
        BlockingVfs::remove(self.vfs(&path), &path, true).unwrap();
    }

    /// The user removes a folder and makes one of the same name at once, which gets the creation time of the old one, as on
    /// Windows.
    pub(super) fn make_folder_anew(&self, path: &str) {
        let at = test_path(path);
        let vfs = self.vfs(&at);
        let born = BlockingVfs::stat(vfs, &at).unwrap().born.unwrap();
        self.remove(path);
        self.put_folder(path);
        vfs.repeat_born(&in_root(&at), born.parse().unwrap());
    }

    pub(super) fn tree(&self) -> Tree {
        let mut tree = Tree::new();
        for vfs in [&self.media, &self.backup] {
            add_items(vfs, vfs.root(), &mut tree);
        }
        tree
    }

    /// Runs a new job to its end.
    pub(super) fn job(&self, id: &str, operations: Vec<Operation>) -> JobId {
        self.job_with(id, operations, ConflictPolicy::Skip, None)
    }

    pub(super) fn job_with(
        &self,
        id: &str,
        operations: Vec<Operation>,
        conflict_policy: ConflictPolicy,
        cut: Option<Cut>,
    ) -> JobId {
        let id = self.new_job(id, operations, conflict_policy);
        self.run(&id, cut);
        id
    }

    /// A job that did not run yet.
    pub(super) fn new_job(
        &self,
        id: &str,
        operations: Vec<Operation>,
        conflict_policy: ConflictPolicy,
    ) -> JobId {
        let plan = Plan {
            id: PlanId::parse(id).unwrap(),
            title: "Test".into(),
            origin: PlanOrigin::Core,
            operations,
            conflict_policy,
            undo: None,
        };
        let id = job_id(id);
        let new = NewJob {
            id: id.clone(),
            owner_id: UserId::owner(),
            now: 1,
        };
        self.save(&create_plan_job(new, Arc::new(plan), None));
        id
    }

    /// The records of the job as an older fdash left them: without the time of any step.
    pub(super) fn forget_times(&self, id: &JobId) {
        let records = run(self.jobs.step_records(id, 1000)).unwrap().unwrap();
        for (step, _) in records.done {
            let step = JobStep {
                ended_at: None,
                ..step
            };
            run(self.jobs.save_steps(id, &[step])).unwrap();
        }
    }

    /// Whether a worker of the undo found a folder where one before it had begun to make one.
    pub(super) fn has_untold_folder(&self, undo: &JobId) -> bool {
        let plan = self.stored(undo).plan.unwrap();
        let records = run(self.jobs.step_records(undo, 1000)).unwrap().unwrap();
        let mut done = records.done.iter();
        done.any(|(step, _)| {
            let operation = plan.operations.get(step.operation_index);
            matches!(operation, Some(Operation::Mkdir { .. })) && step.made.is_none()
        })
    }

    pub(super) fn stored(&self, id: &JobId) -> Job {
        run(self.jobs.get(id)).unwrap()
    }

    pub(super) fn save(&self, job: &Job) {
        run(self.jobs.save(job)).unwrap();
    }

    pub(super) fn run(&self, id: &JobId, cut: Option<Cut>) -> ExecutionOutcome {
        self.run_while(id, cut, || {})
    }

    /// Runs a stored job; one that is cut goes on with the next worker, after the user did something. A minute passes before
    /// and after each.
    pub(super) fn run_while(
        &self,
        id: &JobId,
        cut: Option<Cut>,
        user: impl FnOnce(),
    ) -> ExecutionOutcome {
        self.clock.advance(MINUTE_MS);
        let started_at = Some(self.deps.clock.now());
        let job = self.stored(id);
        let plan = job.plan.clone().unwrap();
        let first = self.attempt(id, &plan, cut, false);
        let outcome = first.unwrap_or_else(|| {
            self.clock.advance(MINUTE_MS);
            user();
            self.clock.advance(MINUTE_MS);
            self.attempt(id, &plan, None, true).unwrap()
        });
        let status = match outcome.status {
            ExecutionStatus::Succeeded => JobStatus::Succeeded,
            ExecutionStatus::Cancelled => JobStatus::Cancelled,
            ExecutionStatus::Failed(_) => JobStatus::Failed,
        };
        self.save(&Job {
            status,
            started_at,
            finished_at: Some(self.deps.clock.now()),
            result: Some(outcome.result.clone()),
            keeps_marks: true,
            ..job
        });
        self.clock.advance(MINUTE_MS);
        outcome
    }

    /// One worker; `None` when it was cut.
    pub(super) fn attempt(
        &self,
        id: &JobId,
        plan: &Plan,
        cut: Option<Cut>,
        continues: bool,
    ) -> Option<ExecutionOutcome> {
        let page = RecordedStepPageRequest {
            whole_operations: false,
            after: None,
            limit: 1_000_000,
        };
        let recorded = run(self.jobs.recorded_steps(id, page)).unwrap();
        let recorded = recorded.steps.into_iter();
        let recorded: RecordedSteps = recorded.map(|step| (step.step_ref, step.outcome)).collect();
        let roots = InMemoryRootRegistry::new([self.media.clone(), self.backup.clone()]);
        let reporter = Reporter {
            clock: &self.clock,
            jobs: &self.jobs,
            id,
            cut,
            messages: Mutex::default(),
            partials: Mutex::default(),
        };
        let ran = catch_unwind(AssertUnwindSafe(|| {
            execute_plan(&ExecutionInput {
                job_id: id,
                plan,
                roots: &roots,
                recorded_steps: &recorded,
                continues,
                signal: &CancelSource::default().signal(),
                reporter: &reporter,
                clock: &*self.clock,
                verify_checksum: true,
                mounts: &HashMap::new(),
                plugins: None,
            })
        }));
        match ran {
            Ok(outcome) => Some(outcome),
            Err(reason) if reason.is::<Killed>() => {
                // As the server does when a worker ended.
                for partial in reporter.partials.into_inner().unwrap() {
                    let vfs = roots.provider(partial.root_id()).unwrap();
                    drop(vfs.remove(&partial, false));
                }
                None
            }
            Err(reason) => resume_unwind(reason),
        }
    }

    /// The time of an item.
    pub(super) fn modified(&self, path: &str) -> i64 {
        let path = test_path(path);
        BlockingVfs::stat(self.vfs(&path), &path).unwrap().mtime_ms
    }

    pub(super) fn try_preview(&self, id: &JobId) -> Result<UndoPreview, DomainError> {
        self.preview_within(Limits::default(), id)
    }

    pub(super) fn preview_within(
        &self,
        limits: Limits,
        id: &JobId,
    ) -> Result<UndoPreview, DomainError> {
        let undo = UndoJob::new(Arc::clone(&self.deps), limits);
        run(undo.execute(&UserIdentity::owner(), id))
    }

    pub(super) fn preview(&self, id: &JobId) -> UndoPreview {
        self.try_preview(id).unwrap()
    }

    /// Submits the plan of a preview, as the client does, and runs its job.
    pub(super) fn undo(
        &self,
        preview: &UndoPreview,
        cut: Option<Cut>,
    ) -> (JobId, ExecutionOutcome) {
        self.undo_without(preview, BTreeSet::new(), cut, || {})
    }

    /// As [`Self::undo`], without the steps `excluded`. `user`: what they do while the worker is down.
    pub(super) fn undo_without(
        &self,
        preview: &UndoPreview,
        excluded: BTreeSet<usize>,
        cut: Option<Cut>,
        user: impl FnOnce(),
    ) -> (JobId, ExecutionOutcome) {
        let id = self.submit(preview, excluded);
        let outcome = self.run_while(&id, cut, user);
        (id, outcome)
    }

    pub(super) fn submit(&self, preview: &UndoPreview, excluded: BTreeSet<usize>) -> JobId {
        let plan = &preview.plan.as_ref().expect("something goes back").plan;
        let choices = PlanChoices {
            excluded,
            ..PlanChoices::default()
        };
        let submit = &self.use_cases.submit_plan;
        let submitted = run(submit.execute(&UserIdentity::owner(), &plan.id, &choices));
        submitted.unwrap().job.id
    }
}
