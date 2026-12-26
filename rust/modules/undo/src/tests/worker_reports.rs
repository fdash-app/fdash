//! Records what a worker reports as the server does, and ends the worker where a test says.

use std::panic::resume_unwind;
use std::slice::from_ref;
use std::sync::Mutex;

use fdash_application::Question;
use fdash_application::ports::JobRepository as _;
use fdash_application::testing::{FakeClock, InMemoryJobRepository, run};
use fdash_domain::{
    DomainError, IntendedStep, JobFolder, JobId, JobProgress, JobStep, StepRef, VfsPath,
};
use fdash_job_runtime::executor::{ConflictAnswer, ExecutionReporter, WhenCancelled};
use fdash_json::JsonObject;

/// Longer than the times of folders may differ from those of the steps.
const STEP_MS: i64 = 5000;

/// Where a worker ends: at its `at`-th message (from 1) about what it does, which arrives or does not.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cut {
    pub(super) at: usize,
    pub(super) arrives: bool,
}

/// What ends a worker that is cut.
pub(super) struct Killed;

/// Stores each message at once.
#[derive(Debug)]
pub(super) struct Reporter<'a> {
    pub(super) clock: &'a FakeClock,
    pub(super) jobs: &'a InMemoryJobRepository,
    pub(super) id: &'a JobId,
    pub(super) cut: Option<Cut>,
    pub(super) messages: Mutex<usize>,
    /// Temporary files the worker announced.
    pub(super) partials: Mutex<Vec<VfsPath>>,
}

impl Reporter<'_> {
    fn arrive(&self, stored: impl Future<Output = Result<(), DomainError>>) {
        let at = {
            let mut messages = self.messages.lock().unwrap();
            *messages += 1;
            *messages
        };
        // So that the changes of one job have different times.
        self.clock.advance(STEP_MS);
        let cut = self.cut.filter(|cut| cut.at == at);
        if cut.is_none_or(|cut| cut.arrives) {
            run(stored).unwrap();
        }
        if cut.is_some() {
            resume_unwind(Box::new(Killed));
        }
    }
}

impl ExecutionReporter for Reporter<'_> {
    fn progress(&self, _: &JobProgress) {}

    fn step_started(&self, _: &StepRef, _: Option<&VfsPath>, partial: Option<&VfsPath>) {
        self.partials.lock().unwrap().extend(partial.cloned());
    }

    fn step_done(&self, step: &JobStep) {
        self.arrive(self.jobs.save_steps(self.id, from_ref(step)));
    }

    fn folder_changed(&self, folder: &JobFolder) {
        self.arrive(self.jobs.save_folders(self.id, from_ref(folder)));
    }

    fn steps_intended(&self, steps: &[IntendedStep], _: WhenCancelled) -> bool {
        self.arrive(self.jobs.save_intents(self.id, steps));
        true
    }

    fn ask(&self, _: Question) -> Option<ConflictAnswer> {
        None
    }

    fn warn(&self, _: &str, _: Option<JsonObject>) {}
}
