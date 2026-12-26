//! A plugin's jobs as its pages see them, and what a page was told of them (ADR-0045).

use std::collections::{BTreeMap, HashSet};

use fdash_contracts::{
    ErrorBody, ErrorCode, FrameJob, FrameJobKind, JobDto, JobStatusDto, PlanOrigin,
};

use super::calls::{FoundJob, failure};

/// The plugin's tasks, whoever started them, and the jobs of the plans it proposed.
pub fn page_jobs(jobs: &[JobDto], plugin: &str) -> Vec<FrameJob> {
    jobs.iter()
        .filter_map(|job| page_job(job, plugin))
        .collect()
}

/// One job, unless it is none of the plugin's business. A job waiting for Start is the user's.
pub fn page_job(job: &JobDto, plugin: &str) -> Option<FrameJob> {
    if job.status == JobStatusDto::Draft {
        return None;
    }
    let seen = |kind, task_id, plan_id| FrameJob {
        job_id: job.id.clone(),
        kind,
        task_id,
        plan_id,
        status: job.status,
        progress: job.progress.clone(),
        error: job.error.as_ref().map(|error| ErrorBody {
            details: None,
            ..error.clone()
        }),
    };
    if let Some(task) = job.task.as_ref().filter(|task| task.plugin_id == plugin) {
        let plan = job
            .result
            .as_ref()
            .and_then(|result| result.plan_id.clone());
        return Some(seen(FrameJobKind::Task, Some(task.task_name.clone()), plan));
    }
    let plan = job.plan.as_ref()?;
    let is_its = matches!(&plan.origin, PlanOrigin::Plugin(origin) if origin.plugin_id == plugin);
    is_its.then(|| seen(FrameJobKind::Plan, None, Some(plan.id.clone())))
}

/// What the host does about the jobs.
#[derive(Debug)]
pub(super) enum JobNews {
    Tell(FrameJob),
    /// The core is to be asked for a job; [`PageJobs::found`] takes the answer with these two back.
    Ask {
        last: FrameJob,
        list: u64,
    },
}

/// What a page was told: it hears of each job once, and again when it changed. A job last told unfinished may be missing
/// from a list (it ended while nobody listened and was removed since), so the core is asked until its end is known.
#[derive(Debug, Default)]
pub(super) struct PageJobs {
    told: BTreeMap<String, FrameJob>,
    asked: HashSet<String>,
    /// Counts the lists.
    list: u64,
    jobs: Vec<FrameJob>,
    has_started: bool,
}

impl PageJobs {
    pub fn start(&mut self) -> Vec<JobNews> {
        self.has_started = true;
        self.tell()
    }

    pub fn changed(&mut self, jobs: Vec<FrameJob>) -> Vec<JobNews> {
        self.jobs = jobs;
        self.list += 1;
        self.tell()
    }

    /// The page has just learnt the id of a job it started: it hears its state again, for a short task may have ended
    /// before the page knew which one was its own.
    pub fn known(&mut self, job: &str) -> Vec<JobNews> {
        if self.has(job) {
            self.told.remove(job);
        }
        self.tell()
    }

    pub fn has_task(&self, id: &str) -> bool {
        self.jobs
            .iter()
            .any(|job| job.job_id == id && job.kind == FrameJobKind::Task)
    }

    pub fn found(&mut self, last: FrameJob, list: u64, found: FoundJob) -> Vec<JobNews> {
        self.asked.remove(&last.job_id);
        // Listed again meanwhile: its events say how it is.
        if self.has(&last.job_id) {
            return Vec::new();
        }
        let job = match found {
            FoundJob::Job(job) => job,
            FoundJob::Gone => FrameJob {
                status: JobStatusDto::Failed,
                error: Some(failure(
                    ErrorCode::NotFound,
                    "fdash no longer knows how it ended",
                )),
                ..last
            },
            // Nothing follows from that; the next list may have come already.
            FoundJob::Unknown if list != self.list => return self.tell(),
            FoundJob::Unknown => return Vec::new(),
        };
        self.tell_one(&job).into_iter().collect()
    }

    fn has(&self, id: &str) -> bool {
        self.jobs.iter().any(|job| job.job_id == id)
    }

    fn tell(&mut self) -> Vec<JobNews> {
        if !self.has_started {
            return Vec::new();
        }
        let mut news = Vec::new();
        let is_missing = |id: &str| !self.jobs.iter().any(|job| job.job_id == id);
        self.told
            .retain(|id, last| !(is_missing(id) && is_finished(last)));
        for (id, last) in &self.told {
            if is_missing(id) && self.asked.insert(id.clone()) {
                news.push(JobNews::Ask {
                    last: last.clone(),
                    list: self.list,
                });
            }
        }
        let jobs = std::mem::take(&mut self.jobs);
        news.extend(jobs.iter().filter_map(|job| self.tell_one(job)));
        self.jobs = jobs;
        news
    }

    fn tell_one(&mut self, job: &FrameJob) -> Option<JobNews> {
        if self.told.get(&job.job_id) == Some(job) {
            return None;
        }
        self.told.insert(job.job_id.clone(), job.clone());
        Some(JobNews::Tell(job.clone()))
    }
}

fn is_finished(job: &FrameJob) -> bool {
    matches!(
        job.status,
        JobStatusDto::Succeeded | JobStatusDto::Failed | JobStatusDto::Cancelled
    )
}
