//! One undo of a job at a time: two at once would take each other's half-made changes for the user's work.

use fdash_domain::{DomainError, DomainErrorCode, Job, JobId, JobStatus};

use crate::ports::{JobListFilter, JobOwner, JobRepository};

/// An undo in one of these goes on, or may.
const NOT_ENDED: [JobStatus; 5] = [
    JobStatus::Queued,
    JobStatus::Running,
    JobStatus::WaitingInput,
    JobStatus::Cancelling,
    JobStatus::Interrupted,
];

/// `CONFLICT` with the reason `undoRunning` while an undo of the job `undone` has not ended. The coordinator asks in the
/// turn that adds an undo or its retry; anybody else asks only to say it earlier.
pub async fn check_no_undo_runs(
    jobs: &dyn JobRepository,
    undone: &JobId,
) -> Result<(), DomainError> {
    let filter = JobListFilter {
        owner: JobOwner::All,
        statuses: Some(NOT_ENDED.to_vec()),
        limit: None,
    };
    let not_ended = jobs.list(filter).await?;
    let is_undo = |job: &&Job| job.undoes.as_ref() == Some(undone);
    let Some(undo) = not_ended.iter().find(is_undo) else {
        return Ok(());
    };
    let message = "An undo of this job has not ended yet";
    let details = [
        ("jobId", undone.as_str().into()),
        ("reason", "undoRunning".into()),
        ("undoId", undo.id.as_str().into()),
    ];
    Err(DomainError::new(DomainErrorCode::Conflict, message).with_details(details))
}
