//! The route of the preview: `POST /jobs/:id/undo`.

use std::sync::Arc;

use fdash_application::use_cases::UseCaseDeps;
use fdash_contracts::{IdParams, LeftOutDto, RouteName, UndoPreviewDto};
use fdash_core_api::modules::{Handled, Input, ModuleRoute, Reply, timestamp};
use fdash_core_api::wire::{count_to_dto, plan_to_dto, to_path_dto};
use fdash_domain::JobId;

use crate::rules::{LeftOut, Limits, UndoJob, UndoPreview};

pub(crate) fn routes(deps: Arc<UseCaseDeps>) -> Vec<ModuleRoute> {
    let undo = UndoJob::new(deps, Limits::default());
    let prepared = move |input| prepare(undo.clone(), input);
    vec![ModuleRoute::new(RouteName::UndoJob, prepared)]
}

async fn prepare(undo: UndoJob, mut input: Input) -> Handled {
    let id = JobId::parse(&input.params::<IdParams>()?.id)?;
    let preview = undo.execute(input.caller()?, &id).await?;
    Ok(Reply::new(preview_to_dto(&preview)))
}

fn preview_to_dto(preview: &UndoPreview) -> UndoPreviewDto {
    let plan = preview.plan.as_ref();
    let lost = preview.lost_others.iter().copied();
    UndoPreviewDto {
        plan: plan.map(|stored| plan_to_dto(&stored.plan, Some(timestamp(stored.expires_at)))),
        lost_others: lost.map(count_to_dto).collect(),
        left_out: preview.left_out.iter().map(left_out_to_dto).collect(),
        left_out_count: count_to_dto(preview.left_out_count),
        stopped_early: preview.stopped_early,
    }
}

fn left_out_to_dto(left: &LeftOut) -> LeftOutDto {
    LeftOutDto {
        path: to_path_dto(&left.path),
        to: left.to.as_ref().map(to_path_dto),
        reason: left.reason.as_str().into(),
    }
}
