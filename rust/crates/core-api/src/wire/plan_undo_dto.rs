//! What makes a plan an undo (ADR-0055), for its worker and as it is stored. A client never sees it.

use fdash_contracts as dto;
use fdash_domain::{DomainError, JobId, PlanUndo, UndoGuard};

use super::file_edit_dto::{sha256_from_text, sha256_text};
use super::numbers::whole;
use super::step_record_dto::{
    guard_mark_from_dto, guard_mark_to_dto, own_mark_from_dto, own_mark_to_dto,
};

pub fn plan_undo_to_dto(undo: &PlanUndo) -> dto::WorkerPlanUndo {
    let guards = undo
        .guards
        .iter()
        .map(|guard| dto::WorkerPlanUndoGuardsItem {
            mark: guard.mark.as_ref().map(guard_mark_to_dto),
            only_rename: guard.only_rename,
            sha256: guard.content.as_ref().map(sha256_text),
            until: guard.until.map(fdash_json::from_integer),
        });
    dto::WorkerPlanUndo {
        job_id: undo.job_id.to_string(),
        partial: undo.is_partial,
        guards: guards.collect(),
        own: undo.own.iter().map(own_mark_to_dto).collect(),
    }
}

pub fn plan_undo_from_dto(undo: &dto::WorkerPlanUndo) -> Result<PlanUndo, DomainError> {
    let guards = undo.guards.iter().map(|guard| {
        let mark = guard.mark.as_ref().map(guard_mark_from_dto).transpose()?;
        let content = guard.sha256.as_ref().map(|sum| sha256_from_text(sum));
        Ok(UndoGuard {
            mark,
            only_rename: guard.only_rename,
            content: content.transpose()?,
            until: guard.until.map(whole),
        })
    });
    let own = undo.own.iter().map(own_mark_from_dto);
    Ok(PlanUndo {
        job_id: JobId::parse(&undo.job_id)?,
        is_partial: undo.partial,
        guards: guards.collect::<Result<_, DomainError>>()?,
        own: own.collect::<Result<_, _>>()?,
    })
}
