//! Jobs that wait for a plugin: an interrupted job and a draft say which plugin they need that does not run, and why.

use fdash_domain::{DomainError, Job, JobDraft, JobKind, JobStatus};

use super::coordination::Coordination;

impl Coordination {
    /// Why a plugin that a job needs does not run now, for one that can wait for it: nobody waits for a download later.
    pub(super) fn not_running(&self, job: &Job) -> Option<DomainError> {
        let plugins = self.deps.plugin_tasks.as_ref();
        let plugins = plugins.filter(|_| job.kind != JobKind::Download)?;
        plugins.not_running(job)
    }

    /// Brings the reason of every waiting job up to date and answers these jobs.
    pub(super) async fn tell_why_jobs_wait(&self) -> Result<Vec<Job>, DomainError> {
        let waiting = [JobStatus::Interrupted, JobStatus::Draft];
        let mut jobs = self.stored(&waiting).await?;
        for job in &mut jobs {
            self.tell_why_it_waits(job).await;
        }
        Ok(jobs)
    }

    /// The time of a template begins anew when its plugin is back, as nobody could start it before. That of a clipboard stays:
    /// it says which one is the newest, which a paste takes.
    pub(super) async fn tell_why_it_waits(&self, job: &mut Job) {
        let why = self.not_running(job);
        if job.error == why {
            return;
        }
        if why.is_none() && matches!(job.draft.as_deref(), Some(JobDraft::PlanTemplate(_))) {
            job.created_at = self.deps.clock.now();
        }
        job.error = why;
        // Saving logs its failure; the next time tries again.
        drop(self.save(job).await);
    }
}
