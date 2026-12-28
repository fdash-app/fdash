//! Jobs that wait for a plugin: an interrupted job and a draft say which plugin they need that does not run, and why.

use fdash_domain::{DomainError, Job, JobKind, JobStatus};

use super::coordination::Coordination;

impl Coordination {
    /// Why a plugin that a job needs does not run now, for one that can wait for it: nobody waits for a download later.
    pub(super) fn not_running(&self, job: &Job) -> Option<DomainError> {
        let plugins = self.deps.plugin_tasks.as_ref();
        let plugins = plugins.filter(|_| job.kind != JobKind::Download)?;
        plugins.not_running(job)
    }

    /// Brings the reason of every waiting job up to date.
    pub(super) async fn tell_why_jobs_wait(&self) -> Result<(), DomainError> {
        let waiting = [JobStatus::Interrupted, JobStatus::Draft];
        for mut job in self.stored(&waiting).await? {
            self.tell_why_it_waits(&mut job).await;
        }
        Ok(())
    }

    /// The time of a draft begins anew when its plugin is back, as nobody could start it before.
    pub(super) async fn tell_why_it_waits(&self, job: &mut Job) {
        let why = self.not_running(job);
        if job.error == why {
            return;
        }
        if why.is_none() && job.status == JobStatus::Draft {
            job.created_at = self.deps.clock.now();
        }
        job.error = why;
        // Saving logs its failure; the next time tries again.
        drop(self.save(job).await);
    }
}
