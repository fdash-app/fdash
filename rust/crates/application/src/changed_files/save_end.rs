//! What became of a save. The step of its job tells it, and where that says nothing, the file itself: never the status of the job, which
//! also succeeds when it left the file alone.

use fdash_domain::{
    DomainError, DomainErrorCode, JobId, JobStatus, JobStepStatus, PlanId, StepRef,
};

use super::steps::{encoding_after, taken_by, text_after};
use super::{ChangedFiles, Look, look_at};
use crate::ports::{ChangedFile, KeptOriginal, PendingSave, error_field};
use crate::{ChangedFileChange, ChangedFileEnd, JobView, NotSaved, NotSavedReason};

/// How far a save is.
pub(crate) enum SaveState {
    /// Its plan waits for the user.
    Planned(PlanId),
    /// Its job is queued or runs.
    Running(Box<JobView>),
    /// There is nothing any more that could still write the file; with the job, unless that was never made or is removed.
    Over(Option<Box<JobView>>),
}

/// What the recorded step of a save says.
enum StepEnd {
    Done,
    Left(DomainErrorCode),
    Unknown,
}

impl ChangedFiles {
    pub(crate) async fn state_of(
        &self,
        file: &ChangedFile,
        save: &PendingSave,
    ) -> Result<SaveState, DomainError> {
        if let Some(state) = self.job_of(&save.id).await? {
            return Ok(state);
        }
        let plans = &self.0.deps.plans;
        let plan_id = PlanId::parse(save.id.as_str())?;
        // No access to the plan, which would keep it from expiring.
        if plans.holds(&plan_id, &file.owner_id).await {
            return Ok(SaveState::Planned(plan_id));
        }
        // Confirmed in between: a plan goes only after its job is there.
        let job = self.job_of(&save.id).await?;
        Ok(job.unwrap_or(SaveState::Over(None)))
    }

    async fn job_of(&self, id: &JobId) -> Result<Option<SaveState>, DomainError> {
        let view = match self.0.deps.scheduler.live(id) {
            Some(view) => view,
            None => match self.0.deps.jobs.get(id).await {
                Ok(job) => job.into(),
                Err(error) if error.code == DomainErrorCode::NotFound => return Ok(None),
                Err(error) => return Err(error),
            },
        };
        let view = Box::new(view);
        Ok(Some(if view.job.status.has_ended() {
            SaveState::Over(Some(view))
        } else {
            SaveState::Running(view)
        }))
    }

    /// Notes the end of the file's save if it is over, and answers what is kept now; `None` when all of it is saved. The caller holds
    /// the lock of the file.
    pub(crate) async fn settled(
        &self,
        file: ChangedFile,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let Some(save) = file.saving.clone() else {
            return Ok(Some(file));
        };
        let SaveState::Over(job) = self.state_of(&file, &save).await? else {
            return Ok(Some(file));
        };
        let status = job.as_ref().map(|view| view.job.status);
        if status == Some(JobStatus::Interrupted) {
            self.give_up(&save.id).await;
        }
        let step = match &job {
            Some(_) => self.step_of(&save.id).await?,
            None => StepEnd::Unknown,
        };
        if matches!(step, StepEnd::Done) {
            return self.saved(file, save.up_to).await;
        }
        // An unfinished record, a job that was killed or removed: it may have written the file all the same.
        let look = look_at(&self.0.deps.resolver, &file.path).await;
        if let Ok(Look::File { bytes, .. }) = &look
            && *bytes == self.text_of(&file, save.up_to).await?
        {
            let Err(error) = self.confirm_kept(&file).await else {
                return self.saved(file, save.up_to).await;
            };
            let fields = [
                ("jobId", save.id.as_str().into()),
                ("error", error_field(&error)),
            ];
            let message = "The disk does not confirm a file that a save wrote";
            self.0.deps.logger.warn(message, fields);
            return self
                .not_saved(file, save, NotSavedReason::Failed)
                .await
                .map(Some);
        }
        let error = job.and_then(|view| view.job.error);
        let code = match step {
            StepEnd::Left(code) => Some(code),
            _ => error.map(|error| error.code),
        };
        let reason = reason_of(status, code, look.as_ref().ok());
        self.not_saved(file, save, reason).await.map(Some)
    }

    /// [`Self::settled`] for who only reads: a disk that has no room for the end of a save hides no text. The next one notes it.
    pub(crate) async fn settled_or_stored(&self, file: ChangedFile) -> Option<ChangedFile> {
        let stored = file.clone();
        self.settled(file).await.unwrap_or_else(|error| {
            self.log_lost(Some(&stored.id), &error);
            Some(stored)
        })
    }

    /// Waits until the disk keeps what is in the user's file. Without the record of a finished step nobody has: a power cut could
    /// take the file, and the kept text is gone by then. It is one small file, on a thread that may block.
    async fn confirm_kept(&self, file: &ChangedFile) -> Result<(), DomainError> {
        let provider = self.0.deps.resolver.provider(&file.path).await?;
        provider.sync(std::slice::from_ref(&file.path)).await
    }

    /// The file was found with the text up to a step, which nobody noted: [`Self::saved`] once the disk keeps it.
    pub(crate) async fn found_saved(
        &self,
        file: ChangedFile,
        up_to: u64,
    ) -> Result<Option<ChangedFile>, DomainError> {
        self.confirm_kept(&file).await?;
        self.saved(file, up_to).await
    }

    /// An interrupted save is not to be resumed: what it would write may be old by then. The user saves again.
    async fn give_up(&self, job: &JobId) {
        if let Err(error) = self.0.deps.scheduler.cancel(job).await {
            let fields = [
                ("jobId", job.as_str().into()),
                ("error", error_field(&error)),
            ];
            let message = "Cannot cancel an interrupted save";
            self.0.deps.logger.warn(message, fields);
        }
    }

    async fn step_of(&self, job: &JobId) -> Result<StepEnd, DomainError> {
        let only = StepRef::new(0, &[]);
        let step = self.0.deps.jobs.ended_step(job, &only).await?;
        Ok(match step.map(|step| (step.status, step.error_code)) {
            Some((JobStepStatus::Done, _)) => StepEnd::Done,
            Some((_, Some(code))) => StepEnd::Left(code),
            _ => StepEnd::Unknown,
        })
    }

    /// The text up to a step.
    pub(crate) async fn text_of(
        &self,
        file: &ChangedFile,
        up_to: u64,
    ) -> Result<Vec<u8>, DomainError> {
        let text = self.text_kept(&file.id).await?;
        Ok(text_after(file.original.step, &text, up_to)?.bytes())
    }

    /// The disk keeps the file with the text up to a step: that is the original now, or nothing is kept any more.
    async fn saved(
        &self,
        file: ChangedFile,
        up_to: u64,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let text = self.text_kept(&file.id).await?;
        let bytes = text_after(file.original.step, &text, up_to)?.bytes();
        let later = text.steps.iter().map(|kept| &kept.step);
        let later = later.filter(|step| step.number > up_to);
        let rebased = ChangedFile {
            encoding: encoding_after(&file, &text, up_to),
            original: KeptOriginal {
                sha256: fdash_file_changes::sha256(&bytes),
                size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                step: up_to,
            },
            steps_bytes: later.map(taken_by).sum(),
            used_at: self.0.deps.clock.now(),
            saving: None,
            tried: None,
            ..file
        };
        let is_all = rebased.last_step == up_to;
        if is_all {
            self.store().remove(&rebased.id).await?;
        } else {
            self.store().rebase(&rebased, &bytes).await?;
        }
        self.tell(ChangedFileChange {
            file: rebased.clone(),
            saved_up_to: Some(up_to),
            not_saved: None,
            ended: is_all.then_some(ChangedFileEnd::Saved),
        });
        Ok((!is_all).then_some(rebased))
    }

    /// Until now nobody could know, so the time to come back to the text begins anew.
    async fn not_saved(
        &self,
        file: ChangedFile,
        save: PendingSave,
        reason: NotSavedReason,
    ) -> Result<ChangedFile, DomainError> {
        let file = ChangedFile {
            used_at: self.0.deps.clock.now(),
            saving: None,
            ..file
        };
        self.store().update(&file, &[]).await?;
        self.tell(ChangedFileChange {
            file: file.clone(),
            saved_up_to: None,
            not_saved: Some(NotSaved { save, reason }),
            ended: None,
        });
        Ok(file)
    }
}

fn reason_of(
    status: Option<JobStatus>,
    code: Option<DomainErrorCode>,
    look: Option<&Look>,
) -> NotSavedReason {
    use DomainErrorCode as Code;
    match (status, code) {
        // Its plan was discarded or expired.
        (None | Some(JobStatus::Cancelled), _) => NotSavedReason::Cancelled,
        (Some(JobStatus::Interrupted), _) => NotSavedReason::Interrupted,
        (_, Some(Code::NotFound | Code::NotADirectory)) => NotSavedReason::Gone,
        (_, Some(Code::PermissionDenied | Code::RootReadOnly)) => NotSavedReason::ReadOnly,
        (_, Some(Code::NoSpace)) => NotSavedReason::NoSpace,
        // Of a step that was left out, only a program that holds the file has this code.
        (Some(JobStatus::Succeeded), Some(Code::IoError)) => NotSavedReason::InUse,
        (
            _,
            Some(Code::Conflict | Code::AlreadyExists | Code::ValidationError | Code::OutsideRoot),
        ) => NotSavedReason::Changed,
        // A file that was gone is there again, so it was not written over.
        (Some(JobStatus::Succeeded), None) if !matches!(look, Some(Look::Gone) | None) => {
            NotSavedReason::Changed
        }
        _ => NotSavedReason::Failed,
    }
}
