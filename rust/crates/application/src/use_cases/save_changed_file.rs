//! Saves a kept changed file into the user's file, by a job.

use std::num::NonZeroUsize;

use fdash_domain::{
    ChangedFileId, ConflictPolicy, DomainError, EditPiece, ExpectedFile, FileContent, FileEdit,
    FilePart, Job, JobId, MAX_EDIT_PIECES, Operation, Plan, PlanId, PlanOrigin, UserIdentity,
};
use fdash_file_changes::{Edit, Piece, sha256};

use super::plan_checks::PlanChecks;
use crate::JobView;
use crate::changed_files::{
    Look, MAX_CHANGED_TEXT_BYTES, SaveState, conflict, hex_of, look_at, text_after,
};
use crate::plugins::{ArrivedPlan, TakenPlan, take_plan};
use crate::ports::{AccessAction, ChangedFile, KeptText, PendingSave, StoredPlan};

#[derive(Debug, Clone)]
pub struct SaveRequest {
    pub claim: String,
    /// The last step to save.
    pub up_to: u64,
    /// The plugin on whose screen the user saves.
    pub plugin_id: String,
    /// Without the preview, if that may be.
    pub is_direct: bool,
    /// The SHA-256 of the text that the view shows for that step, if it says so.
    pub shown: Option<[u8; 32]>,
}

/// What became of a save.
#[derive(Debug, Clone, PartialEq)]
pub enum SaveOutcome {
    Job(Box<JobView>),
    Plan(StoredPlan),
    /// The file has this text already.
    Saved,
}

/// What a save has to do.
enum Todo {
    /// The file has the text up to a step, though nobody noted it.
    Note(u64),
    Write(Operation),
}

use_case! {
    /// Saves the text up to a step. The file has to be the original, byte by byte, or gone; anything else is somebody else's change,
    /// which is never written over. The file changes only by the job, which looks at it once more. The save is noted before its job is
    /// submitted, and its end by [`crate::changed_files::ChangedFiles::job_ended`]. The same save once more is the same job.
    SaveChangedFile
}

impl SaveChangedFile {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        id: &ChangedFileId,
        request: SaveRequest,
    ) -> Result<SaveOutcome, DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Write)
            .await?;
        let files = &deps.changed_files;
        let _lock = files.lock(id).await;
        let file = files.claimed(&identity.id, id, &request.claim).await?;
        deps.check_path(identity, AccessAction::Write, &file.path)
            .await?;
        let up_to = request.up_to;
        if up_to > file.last_step {
            let message = "The last step to save is not kept yet";
            let last = u32::try_from(file.last_step).unwrap_or(u32::MAX);
            return Err(conflict(
                "stepMissing",
                message,
                [("lastStep", last.into())],
            ));
        }
        if let Some(shown) = request.shown
            && up_to >= file.original.step
            && sha256(&files.text_of(&file, up_to).await?) != shown
        {
            // Whoever is wrong here, the file stays as it is.
            let message = "What fdash keeps is not the text that is shown";
            return Err(conflict("textDiffers", message, []));
        }
        let Some(file) = files.settled(file).await? else {
            return Ok(SaveOutcome::Saved);
        };
        if let Some(running) = self.pending(&file, up_to).await? {
            return Ok(running);
        }
        if up_to < file.original.step {
            return Ok(SaveOutcome::Saved);
        }
        let operation = match self.todo(&file, up_to).await? {
            Todo::Write(operation) => operation,
            Todo::Note(noted) => {
                let left = files.found_saved(file, noted).await?;
                let Some(file) = left.filter(|_| noted < up_to) else {
                    return Ok(SaveOutcome::Saved);
                };
                return self.write(identity, file, request).await;
            }
        };
        self.submit(identity, file, request, operation).await
    }

    /// A save that has not ended: the answer when it is the same one, else a conflict. A plan that nobody confirmed gives way.
    async fn pending(
        &self,
        file: &ChangedFile,
        up_to: u64,
    ) -> Result<Option<SaveOutcome>, DomainError> {
        let Some(save) = &file.saving else {
            return Ok(None);
        };
        if save.up_to == up_to {
            let files = &self.deps.changed_files;
            let mut state = files.state_of(file, save).await?;
            if let SaveState::Planned(plan) = &state {
                if let Ok(plan) = self.deps.plans.get(plan, &file.owner_id).await {
                    return Ok(Some(SaveOutcome::Plan(plan)));
                }
                // Confirmed or gone at this moment.
                state = files.state_of(file, save).await?;
            }
            return Ok(match state {
                SaveState::Running(job) => Some(SaveOutcome::Job(job)),
                SaveState::Planned(_) | SaveState::Over(_) => None,
            });
        }
        self.deps.end_pending_plan(file).await?;
        Ok(None)
    }

    /// Saves what follows a save that was just noted.
    async fn write(
        &self,
        identity: &UserIdentity,
        file: ChangedFile,
        request: SaveRequest,
    ) -> Result<SaveOutcome, DomainError> {
        match self.todo(&file, request.up_to).await? {
            Todo::Write(operation) => self.submit(identity, file, request, operation).await,
            Todo::Note(noted) => {
                self.deps.changed_files.found_saved(file, noted).await?;
                Ok(SaveOutcome::Saved)
            }
        }
    }

    /// Compares the file on the disk with the original and the text.
    async fn todo(&self, file: &ChangedFile, up_to: u64) -> Result<Todo, DomainError> {
        let files = &self.deps.changed_files;
        let kept = files.text_kept(&file.id).await?;
        let base = file.original.step;
        let changes = text_after(base, &kept, up_to)?;
        let text = changes.bytes();
        let (bytes, mtime_ms) = match look_at(&self.deps.resolver, &file.path).await? {
            Look::File { bytes, mtime_ms } => (bytes, mtime_ms),
            Look::Gone => {
                return Ok(Todo::Write(Operation::WriteFile {
                    path: file.path.clone(),
                    content: FileContent::new(text),
                }));
            }
            Look::TooLarge | Look::Other => return Err(changed(None)),
        };
        if bytes == text {
            return Ok(Todo::Note(up_to));
        }
        if let Some(tried) = file.tried.filter(|tried| *tried <= file.last_step)
            && bytes == text_after(base, &kept, tried)?.bytes()
        {
            return Ok(Todo::Note(tried));
        }
        if bytes != kept.original {
            return Err(changed(Some(&bytes)));
        }
        let pieces = NonZeroUsize::new(MAX_EDIT_PIECES).unwrap_or(NonZeroUsize::MIN);
        let edit = edit_of(file, &kept, mtime_ms, changes.edit(pieces));
        Ok(Todo::Write(Operation::EditFile(Box::new(edit))))
    }

    async fn submit(
        &self,
        identity: &UserIdentity,
        file: ChangedFile,
        request: SaveRequest,
        operation: Operation,
    ) -> Result<SaveOutcome, DomainError> {
        let deps = &self.deps;
        let id = deps.ids.next();
        let name = file.path.name().map(ToString::to_string);
        let plan = Plan {
            id: PlanId::parse(&id)?,
            title: format!("Save \"{}\"", name.unwrap_or_default()).into(),
            origin: PlanOrigin::Plugin {
                plugin_id: request.plugin_id,
            },
            operations: vec![operation],
            // A file that appears where one was gone stays.
            conflict_policy: ConflictPolicy::Skip,
            undo: None,
            shows: None,
        };
        let checks = deps.plan_checks();
        let taken = take_plan(ArrivedPlan {
            checks: PlanChecks {
                // What was kept can be saved, whatever a plugin may bring.
                max_write_file_bytes: checks.max_write_file_bytes.max(MAX_CHANGED_TEXT_BYTES),
                ..checks
            },
            plans: &*deps.plans,
            identity,
            plan,
            is_direct: request.is_direct,
            command_id: None,
            now: deps.clock.now(),
        });
        let taken = taken.await?;
        let save = PendingSave {
            id: JobId::parse(&id)?,
            up_to: request.up_to,
        };
        let file = ChangedFile {
            saving: Some(save),
            tried: Some(request.up_to),
            used_at: deps.clock.now(),
            ..file
        };
        let files = &deps.changed_files;
        let noted = files.store().update(&file, &[]).await;
        match taken {
            TakenPlan::Pending(stored) => {
                if let Err(error) = noted {
                    deps.plans.delete(&stored.plan.id, &identity.id).await;
                    return Err(error);
                }
                files.publish(file);
                Ok(SaveOutcome::Plan(stored))
            }
            TakenPlan::Direct(job) => {
                noted?;
                files.publish(file.clone());
                self.start(file, *job).await
            }
        }
    }

    async fn start(&self, file: ChangedFile, job: Job) -> Result<SaveOutcome, DomainError> {
        match self.deps.scheduler.submit(job).await {
            Ok(job) => Ok(SaveOutcome::Job(Box::new(job.into()))),
            Err(error) => {
                // Nothing runs, so the save is over. What cannot be noted now is noted at the next request.
                if let Err(unnoted) = self.deps.changed_files.settled(file).await {
                    let fields = [("error", crate::ports::error_field(&unnoted))];
                    let message = "Cannot note the end of a save";
                    self.deps.logger.error(message, fields);
                }
                Err(error)
            }
        }
    }
}

/// The edit that makes the text of the original. The job compares all of the old file, not only what goes: whatever somebody else
/// changed in it, the edit was not made for that.
fn edit_of(file: &ChangedFile, kept: &KeptText, mtime_ms: i64, edit: Edit) -> FileEdit {
    let length = file.original.size;
    let whole = FilePart {
        offset: 0,
        length,
        sha256: sha256(&kept.original),
    };
    let expected = ExpectedFile {
        size: length,
        mtime_ms,
        parts: (length > 0).then_some(whole).into_iter().collect(),
    };
    let pieces = edit.pieces.into_iter().map(|piece| match piece {
        Piece::Old { offset, length } => EditPiece::Old { offset, length },
        Piece::New { length } => EditPiece::New { length },
    });
    let content = FileContent::new(edit.content);
    let path = file.path.clone();
    FileEdit::new(path, expected, pieces.collect(), content, Vec::new(), false)
}

fn changed(bytes: Option<&[u8]>) -> DomainError {
    let message = "The file was changed by somebody else";
    match bytes {
        Some(bytes) => {
            let digest = hex_of(&sha256(bytes));
            conflict("changed", message, [("sha256", digest.into())])
        }
        None => conflict("changed", message, []),
    }
}
