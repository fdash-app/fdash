//! Prepares the undo of a finished job.

use std::sync::Arc;

use fdash_application::jobs::check_no_undo_runs;
use fdash_application::ports::{AccessAction, StoredPlan};
use fdash_application::use_cases::UseCaseDeps;
use fdash_domain::{
    ConflictPolicy, DomainError, DomainErrorCode, JobId, JobStatus, Plan, PlanId, PlanOrigin,
    PlanUndo, UserIdentity,
};

use super::left_out::LeftOut;
use super::limits::Limits;
use super::looker::Looker;
use super::planner::{Began, WayBack, plan_way_back};

/// What an undo would do.
#[derive(Debug, Clone)]
pub(crate) struct UndoPreview {
    /// `None` when nothing can go back.
    pub(crate) plan: Option<StoredPlan>,
    /// Operations of the plan whose item replaced another one, which stays lost.
    pub(crate) lost_others: Vec<usize>,
    pub(crate) left_out: Vec<LeftOut>,
    pub(crate) left_out_count: usize,
    /// The folders that go back whole hold more than a preview looks at; the worker looks at the rest.
    pub(crate) stopped_early: bool,
}

/// Looks at what a job of the user left and keeps a pending plan that takes it back. Changes nothing: the plan is
/// submitted as any other, and its worker looks again before each change.
#[derive(Debug, Clone)]
pub(crate) struct UndoJob {
    deps: Arc<UseCaseDeps>,
    limits: Limits,
}

impl UndoJob {
    pub(crate) fn new(deps: Arc<UseCaseDeps>, limits: Limits) -> Self {
        Self { deps, limits }
    }

    pub(crate) async fn execute(
        &self,
        identity: &UserIdentity,
        id: &JobId,
    ) -> Result<UndoPreview, DomainError> {
        let deps = &*self.deps;
        let control = AccessAction::Control;
        let job = deps.own_job(identity, id, control).await?.job;
        let undone = job.undoable_plan()?;
        check_no_undo_runs(&*deps.jobs, id).await?;
        deps.check_plan_access(identity, undone).await?;
        deps.check_disks(&job).await?;
        let records = deps.jobs.step_records(id, self.limits.records).await?;
        let records = records.ok_or_else(|| self.too_large(id))?;
        let looker = Looker::new(deps, identity, self.limits.walked);
        let began = Began {
            at: job.started_at.unwrap_or(job.created_at),
            was_cut_off: job.status != JobStatus::Succeeded,
        };
        let WayBack {
            operations,
            guards,
            lost_others,
            left,
            own,
            stopped_early,
        } = plan_way_back((id, undone), began, records, looker).await?;
        if operations.len() > self.limits.operations {
            return Err(self.too_large(id));
        }
        let mut plan = None;
        if !operations.is_empty() {
            let undo = Plan {
                id: PlanId::parse(&deps.ids.next())?,
                title: format!("Undo: {}", undone.title.to_string_lossy()).into(),
                origin: PlanOrigin::Core,
                operations,
                conflict_policy: ConflictPolicy::Skip,
                undo: Some(PlanUndo {
                    job_id: id.clone(),
                    is_partial: left.may_go_later(),
                    guards,
                    own,
                }),
                shows: None,
            };
            let undo = deps.checked_plan(identity, undo).await?;
            plan = Some(deps.plans.put(undo, &identity.id).await);
        }
        Ok(UndoPreview {
            plan,
            lost_others,
            left_out_count: left.count(),
            left_out: left.shown,
            stopped_early,
        })
    }

    fn too_large(&self, id: &JobId) -> DomainError {
        let most = self.limits.operations;
        let message = format!("This job did too much for an undo, which has at most {most} steps");
        DomainError::new(DomainErrorCode::Unsupported, message)
            .with_details([("jobId", id.as_str().into()), ("reason", "tooLarge".into())])
    }
}
