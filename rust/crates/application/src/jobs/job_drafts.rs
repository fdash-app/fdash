//! Jobs that are not started yet or start again, that is clipboard drafts as jobs (created, replaced,
//! pasted: a draft becomes the queued job of its first paste or Start, and expired) and the retry of a failed job (a
//! new queued job).

use std::sync::Arc;

use fdash_domain::{
    DomainError, DomainErrorCode, Job, JobId, JobStatus, Plan, RootId, UserId, consume_draft,
    mark_retried,
};

use super::coordination::Coordination;
use super::job_rules::{job_error, refused, refused_in_status};
use super::one_undo::check_no_undo_runs;
use super::prepared_retries::as_prepared;
use crate::ports::{JobListFilter, JobOwner, error_field};

impl Coordination {
    pub(super) async fn create_draft(&self, job: Job) -> Result<Job, DomainError> {
        if !is_draft(&job) {
            let message = format!("Only a draft can be created, not '{}'", job.status);
            return Err(refused(message, &job.id));
        }
        self.check_new(&job.id).await?;
        let replaced = if job.is_clipboard_draft() {
            self.clipboard_of(&job.owner_id).await?
        } else {
            Vec::new()
        };
        // Saved first: when it cannot be, the earlier clipboard stays.
        self.save(&job).await?;
        for old in replaced {
            self.drop_replaced(&old).await;
        }
        Ok(job)
    }

    /// The owner's clipboard drafts: one, as a new one replaces it.
    async fn clipboard_of(&self, owner: &UserId) -> Result<Vec<Job>, DomainError> {
        let filter = JobListFilter {
            owner: JobOwner::User(owner.clone()),
            statuses: Some(vec![JobStatus::Draft]),
            limit: None,
        };
        let mut drafts = self.deps.jobs.list(filter).await?;
        drafts.retain(Job::is_clipboard_draft);
        Ok(drafts)
    }

    /// The new clipboard is saved, so a failure here is logged and does not fail the copy.
    async fn drop_replaced(&self, old: &Job) {
        match self.deps.jobs.delete(&old.id).await {
            Ok(()) => self.publish_removed(old),
            Err(error) if error.code == DomainErrorCode::NotFound => {}
            Err(error) => {
                let fields = [
                    ("jobId", old.id.as_str().into()),
                    ("error", error_field(&error)),
                ];
                let message = "Cannot remove the replaced clipboard draft";
                self.deps.logger.error(message, fields);
            }
        }
    }

    pub(super) async fn consume_draft(
        self: &Arc<Self>,
        id: &JobId,
        plan: Arc<Plan>,
        disks: Vec<(RootId, u64)>,
    ) -> Result<Job, DomainError> {
        let draft = self.draft(id).await?;
        let mut queued = consume_draft(&draft, plan, self.deps.clock.now())?;
        queued.disks = disks;
        // Why it could not be started before.
        queued.error = None;
        self.save(&queued).await?;
        Ok(self.enqueue(queued).await)
    }

    /// A failed job's retry (`JobScheduler::retry`): gives the new job the steps the failed one recorded,
    /// marks the failed job `retried_as`, then queues the new one. When one of these fails, the new job
    /// is removed and the failed one stays unmarked.
    pub(super) async fn retry(
        self: &Arc<Self>,
        failed_id: &JobId,
        retry: Job,
    ) -> Result<Job, DomainError> {
        let failed = self.latest(failed_id).await?;
        let marked = mark_retried(&failed, retry.id.clone())?;
        if retry.status != JobStatus::Queued || self.state().current(&retry.id).is_some() {
            return Err(refused("A retry must be a new queued job", &retry.id));
        }
        self.check_new(&retry.id).await?;
        if let Some(undone) = &retry.undoes {
            check_no_undo_runs(&*self.deps.jobs, undone).await?;
        }
        // Not a job that can run before it has every step: a server stopped here must not start it.
        self.deps.jobs.save(&as_prepared(retry.clone())).await?;
        if let Err(error) = self.give_steps(&marked, &retry.id).await {
            drop(self.deps.jobs.delete(&retry.id).await);
            return Err(error);
        }
        if let Err(error) = self.save(&retry).await {
            drop(self.deps.jobs.delete(&retry.id).await);
            // Saving logs its own failure; the first one is the answer.
            drop(self.save(&failed).await);
            return Err(error);
        }
        Ok(self.enqueue(retry).await)
    }

    /// The mark comes last: it tells a later start that the retry has every step.
    async fn give_steps(&self, marked: &Job, retry_id: &JobId) -> Result<(), DomainError> {
        let copied = self.deps.jobs.copy_recorded_steps(&marked.id, retry_id);
        copied.await?;
        self.save(marked).await
    }

    pub(super) async fn expire_drafts(&self, created_before: i64) -> Result<usize, DomainError> {
        let mut drafts = self.tell_why_jobs_wait().await?;
        // Nobody can start one whose plugin does not run.
        drafts.retain(|draft| {
            is_draft(draft) && draft.created_at < created_before && draft.error.is_none()
        });
        let mut removed = 0;
        for draft in drafts {
            match self.deps.jobs.delete(&draft.id).await {
                Ok(()) => {
                    removed += 1;
                    self.publish_removed(&draft);
                }
                // Gone already is fine; anything else is reported and tried again on the next run.
                Err(error) if error.code == DomainErrorCode::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(removed)
    }

    /// `CONFLICT` when a job has this id.
    async fn check_new(&self, id: &JobId) -> Result<(), DomainError> {
        match self.latest(id).await {
            Ok(_) => {
                let code = DomainErrorCode::Conflict;
                Err(job_error(code, "A job with this id exists", id, []))
            }
            Err(error) if error.code == DomainErrorCode::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// A stored draft; `INVALID_TRANSITION` when the job is something else (a draft already pasted or
    /// started).
    async fn draft(&self, id: &JobId) -> Result<Job, DomainError> {
        let job = self.latest(id).await?;
        if is_draft(&job) {
            return Ok(job);
        }
        let message = "The job is not waiting for Start (any more)";
        Err(refused_in_status(message, &job))
    }
}

fn is_draft(job: &Job) -> bool {
    job.status == JobStatus::Draft && job.draft.is_some()
}
