//! The jobs the core runs, and which of them the app shows.

mod label;
mod tile;

use std::collections::HashMap;

use fdash_contracts::{JobDto, JobQuestionDto, JobStatusDto, WsServerMessage};

pub use label::{LabelForm, job_label, path_text};
pub use tile::{JobKind, JobTile, error_text, job_tile};

/// How long the tile of a job that ended well stays.
pub const JOB_LINGER_MS: u64 = 3000;

/// What a change of the jobs means for the rest of the app.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobChanges {
    /// Jobs that ended now, so folders may have changed.
    pub ended: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Jobs {
    jobs: Vec<JobDto>,
    /// When a job was seen to end, for those that ended while the app watched.
    ended_at: HashMap<String, u64>,
    /// Another number after every change.
    version: u64,
}

impl Jobs {
    pub fn all(&self) -> &[JobDto] {
        &self.jobs
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn find(&self, id: &str) -> Option<&JobDto> {
        self.jobs.iter().find(|job| job.id == id)
    }

    pub fn replace_all(&mut self, jobs: Vec<JobDto>) {
        self.version += 1;
        self.jobs = jobs;
    }

    pub fn update(&mut self, mut job: JobDto, now: u64) -> JobChanges {
        self.version += 1;
        let known = self.jobs.iter_mut().find(|known| known.id == job.id);
        let was_active = known.as_ref().is_none_or(|known| is_active(known));
        let mut changes = JobChanges::default();
        if was_active && !is_active(&job) {
            self.ended_at.insert(job.id.clone(), now);
            changes.ended.push(job.id.clone());
        }
        match known {
            Some(known) => {
                // The question may come before the update that says the job waits.
                if job.question.is_none() && job.status == JobStatusDto::WaitingInput {
                    job.question = known.question.take();
                }
                *known = job;
            }
            None => self.jobs.push(job),
        }
        changes
    }

    pub fn remove(&mut self, id: &str) {
        self.version += 1;
        self.jobs.retain(|job| job.id != id);
        self.ended_at.remove(id);
    }

    pub fn apply(&mut self, message: WsServerMessage, now: u64) -> JobChanges {
        match message {
            WsServerMessage::JobUpdated(message) => return self.update(message.payload.job, now),
            WsServerMessage::JobRemoved(message) => self.remove(&message.payload.id),
            WsServerMessage::JobProgress(message) => {
                if let Some(job) = self.find_mut(&message.payload.id) {
                    job.progress = message.payload.progress;
                }
            }
            WsServerMessage::JobQuestion(message) => {
                if let Some(job) = self.find_mut(&message.payload.id) {
                    job.question = Some(message.payload.question);
                }
            }
            _ => {}
        }
        JobChanges::default()
    }

    fn find_mut(&mut self, id: &str) -> Option<&mut JobDto> {
        self.version += 1;
        self.jobs.iter_mut().find(|job| job.id == id)
    }

    /// The jobs whose question waits for an answer, oldest first.
    pub fn asking(&self) -> Vec<&JobDto> {
        let asks =
            |job: &&JobDto| job.status == JobStatusDto::WaitingInput && job.question.is_some();
        let mut asking: Vec<_> = self.jobs.iter().filter(asks).collect();
        asking.sort_by_key(|job| job.created_at);
        asking
    }

    /// The jobs in the bar, newest first: those not finished for the user, and for a moment those that ended well.
    pub fn bar(&self, now: u64) -> Vec<&JobDto> {
        self.newest_first(|job| is_pending(job) || self.lingers(job, now))
    }

    pub fn newest_first(&self, keeps: impl Fn(&JobDto) -> bool) -> Vec<&JobDto> {
        let listed = self.jobs.iter().filter(|job| !is_spent(job) && keeps(job));
        let mut jobs: Vec<_> = listed.collect();
        jobs.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        jobs
    }

    fn lingers(&self, job: &JobDto, now: u64) -> bool {
        let ended = self.ended_at.get(&job.id);
        let ended_well = matches!(
            job.status,
            JobStatusDto::Succeeded | JobStatusDto::Cancelled
        );
        ended_well && ended.is_some_and(|at| now < at + JOB_LINGER_MS)
    }

    /// When the next tile leaves the bar.
    pub fn next_change(&self, now: u64) -> Option<u64> {
        let lingering = self.jobs.iter().filter(|job| self.lingers(job, now));
        let ends = lingering.filter_map(|job| self.ended_at.get(&job.id));
        ends.map(|at| at + JOB_LINGER_MS).min()
    }
}

fn is_active(job: &JobDto) -> bool {
    matches!(
        job.status,
        JobStatusDto::Queued
            | JobStatusDto::Running
            | JobStatusDto::WaitingInput
            | JobStatusDto::Cancelling
    )
}

fn is_pending(job: &JobDto) -> bool {
    let has_failed = matches!(job.status, JobStatusDto::Failed | JobStatusDto::Interrupted);
    is_active(job) || (has_failed && job.retried_as.is_none()) || leaves_plan(job)
}

/// A task that left a plan nobody has looked at.
fn leaves_plan(job: &JobDto) -> bool {
    let result = job.result.as_ref();
    job.status == JobStatusDto::Succeeded && result.is_some_and(|result| result.plan_id.is_some())
}

/// A page's task that ended well and left nothing to look at: it was part of the page's work (web-core's `listedJobs`).
fn is_spent(job: &JobDto) -> bool {
    let is_quiet = job.task.as_ref().is_some_and(|task| task.quiet);
    let ended_well = matches!(
        job.status,
        JobStatusDto::Succeeded | JobStatusDto::Cancelled
    );
    let result = job.result.as_ref();
    let is_kept = result.is_some_and(|result| result.plan_id.is_some() || result.report.is_some());
    is_quiet && ended_well && !is_kept
}

pub fn question_id(question: &JobQuestionDto) -> String {
    let id = match question {
        JobQuestionDto::Conflict(question) => &question.question_id,
        JobQuestionDto::Choice(question) => &question.question_id,
        JobQuestionDto::InvalidName(question) => &question.question_id,
    };
    id.to_string_lossy().into_owned()
}
