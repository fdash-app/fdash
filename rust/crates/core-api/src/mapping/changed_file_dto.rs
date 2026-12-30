//! Kept changed files and their steps on the wire (ADR-0061). A failure never repeats the bytes of a step.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fdash_application::ports::{ChangedFile, KeptStep, PendingSave};
use fdash_application::use_cases::SaveOutcome;
use fdash_application::{ChangedFileChange, ChangedFileEnd, NotSavedReason};
use fdash_contracts::{
    ChangedFileClaim, ChangedFileDto, ChangedFileEventDto, ChangedFileEventEnded,
    ChangedFileEventNotSaved, ChangedFileOriginal, ChangedFileSaving, ChangedStepDto,
    ChangedStepKind, NotSavedReasonDto, SaveChangedFileResponseDto, SaveChangedFileResponseJob,
    SaveChangedFileResponsePlan,
};
use fdash_domain::{DomainError, DomainErrorCode};
use fdash_file_changes::{Step, StepKind};

use super::job_dto::view_to_job_dto;
use super::values::{map_values, timestamp};
use crate::wire::{
    plan_to_dto, sha256_text, text_encoding_from_dto, text_encoding_to_dto, to_path_dto,
};

map_values!(kind_to_dto: StepKind => ChangedStepKind { Typed, Undo, Redo });
map_values!(kind_from_dto: ChangedStepKind => StepKind { Typed, Undo, Redo });
map_values!(end_to_dto: ChangedFileEnd => ChangedFileEventEnded { Saved, Discarded, Replaced, Expired });
map_values!(reason_to_dto: NotSavedReason => NotSavedReasonDto {
    Changed, Gone, ReadOnly, InUse, NoSpace, Cancelled, Interrupted, Failed,
});

pub(crate) fn steps_from_dto(steps: Vec<ChangedStepDto>) -> Result<Vec<KeptStep>, DomainError> {
    steps.into_iter().map(step_from_dto).collect()
}

fn step_from_dto(step: ChangedStepDto) -> Result<KeptStep, DomainError> {
    let came = STANDARD.decode(step.came).map_err(|_| {
        let message = format!("The bytes of step {} are not canonical base64", step.number);
        DomainError::new(DomainErrorCode::ValidationError, message)
    })?;
    let encoding = step.encoding.map(text_encoding_from_dto);
    let step = Step {
        number: step.number,
        at: step.at,
        went: step.went,
        came,
        kind: kind_from_dto(step.kind),
        group: step.group,
    };
    Ok(KeptStep { step, encoding })
}

pub(crate) fn step_to_dto(KeptStep { step, encoding }: &KeptStep) -> ChangedStepDto {
    ChangedStepDto {
        number: step.number,
        at: step.at,
        went: step.went,
        came: STANDARD.encode(&step.came),
        kind: kind_to_dto(step.kind),
        group: step.group,
        encoding: encoding.map(text_encoding_to_dto),
    }
}

pub(crate) fn changed_file_to_dto(file: &ChangedFile) -> ChangedFileDto {
    ChangedFileDto {
        id: file.id.as_str().into(),
        path: to_path_dto(&file.path),
        plugin: file.plugin_id.clone(),
        encoding: file.encoding.map(text_encoding_to_dto),
        original: ChangedFileOriginal {
            sha256: sha256_text(&file.original.sha256),
            size: file.original.size,
            step: file.original.step,
        },
        last_step: file.last_step,
        size: file.size,
        started_at: timestamp(file.started_at),
        changed_at: timestamp(file.changed_at),
        claim: ChangedFileClaim {
            id: file.claim.id.as_str().into(),
            view: file.claim.view.as_str().into(),
        },
        saving: file.saving.as_ref().map(saving_to_dto),
    }
}

fn saving_to_dto(save: &PendingSave) -> ChangedFileSaving {
    ChangedFileSaving {
        id: save.id.as_str().into(),
        up_to: save.up_to,
    }
}

pub(crate) fn changed_file_event_to_dto(change: &ChangedFileChange) -> ChangedFileEventDto {
    let not_saved = change.not_saved.as_ref();
    ChangedFileEventDto {
        file: changed_file_to_dto(&change.file),
        saved_up_to: change.saved_up_to,
        not_saved: not_saved.map(|not_saved| ChangedFileEventNotSaved {
            id: not_saved.save.id.as_str().into(),
            up_to: not_saved.save.up_to,
            reason: reason_to_dto(not_saved.reason),
        }),
        ended: change.ended.map(end_to_dto),
    }
}

pub(crate) fn save_outcome_to_dto(outcome: SaveOutcome) -> SaveChangedFileResponseDto {
    match outcome {
        SaveOutcome::Job(job) => SaveChangedFileResponseDto::Job(SaveChangedFileResponseJob {
            job: view_to_job_dto(&job),
        }),
        SaveOutcome::Plan(stored) => {
            SaveChangedFileResponseDto::Plan(SaveChangedFileResponsePlan {
                plan: plan_to_dto(&stored.plan, Some(timestamp(stored.expires_at))),
            })
        }
        SaveOutcome::Saved => SaveChangedFileResponseDto::Saved,
    }
}
