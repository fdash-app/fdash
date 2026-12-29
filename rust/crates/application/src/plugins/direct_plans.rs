//! Plans of plugins that run without the preview (ADR-0061, 4). Only the user's confirmation is left out.

use std::sync::Arc;

use fdash_domain::{
    DomainError, Job, JobId, JobLabel, NewJob, Plan, PlanOrigin, UserIdentity, create_plan_job,
};

use super::{PluginChanges, PluginView};
use crate::ports::{AccessAction, AccessPolicy, AccessResource, PlanStore, StoredPlan};
use crate::use_cases::{PlanChecks, check_plan};

impl PluginView {
    /// Whether a plan of the plugin may run without the preview now: its manifest asks for it, the owner did not take
    /// it back and the plugin runs.
    pub fn may_change_directly(&self) -> bool {
        self.plugin.is_active()
            && self.permissions.changes == PluginChanges::Direct
            && !self.previews_all
    }
}

/// A plan on its way to its job or its preview, with what decides about it.
pub(crate) struct ArrivedPlan<'a> {
    pub(crate) checks: PlanChecks<'a>,
    pub(crate) plans: &'a dyn PlanStore,
    pub(crate) identity: &'a UserIdentity,
    pub(crate) plan: Plan,
    /// Whether the plugin asks to run it without the preview.
    pub(crate) is_direct: bool,
    /// The command that the job is named after, too.
    pub(crate) command_id: Option<String>,
    pub(crate) now: i64,
}

/// What became of a plan.
pub(crate) enum TakenPlan {
    /// It waits for its preview.
    Pending(StoredPlan),
    /// It runs without the preview: its job, which the caller submits at once.
    Direct(Box<Job>),
}

/// Checks a plan and makes it a job, or keeps it for its preview: the one place that decides which, for commands, tasks and
/// what fdash plans for a plugin. It runs without the preview when the plugin asks for that and may do so as it is now, after
/// the checks, and when the plan has nothing that only the preview can settle. The answer is the core's; a client is not asked,
/// and such a plan is never in the store, so none can get at it before it runs.
pub(crate) async fn take_plan(arrived: ArrivedPlan<'_>) -> Result<TakenPlan, DomainError> {
    let ArrivedPlan {
        checks,
        identity,
        is_direct,
        ..
    } = arrived;
    let plan = check_plan(checks, identity, arrived.plan).await?;
    let may = match &plan.origin {
        PlanOrigin::Plugin { plugin_id } if is_direct && plan.may_skip_preview() => {
            checks.plugins.get(plugin_id).await?.may_change_directly()
        }
        _ => false,
    };
    if !may {
        return Ok(TakenPlan::Pending(
            arrived.plans.put(plan, &identity.id).await,
        ));
    }
    let job = direct_job(
        checks.access,
        identity,
        plan,
        arrived.command_id,
        arrived.now,
    )
    .await?;
    Ok(TakenPlan::Direct(Box::new(job)))
}

/// The job of a plan that runs without the preview, named by the plugin and the command it came from. The user has to
/// be allowed what confirming the plan needs. Like the job of a confirmed plan it has the id of the plan.
async fn direct_job(
    access: &dyn AccessPolicy,
    identity: &UserIdentity,
    plan: Arc<Plan>,
    command_id: Option<String>,
    now: i64,
) -> Result<Job, DomainError> {
    let resource = AccessResource::Plan {
        plan_id: plan.id.clone(),
        owner_id: identity.id.clone(),
    };
    access
        .check(identity, AccessAction::Control, resource)
        .await?;
    let new = NewJob {
        id: JobId::parse(plan.id.as_str())?,
        owner_id: identity.id.clone(),
        now,
    };
    let label = match &plan.origin {
        PlanOrigin::Plugin { plugin_id } => Some(JobLabel::Plugin {
            plugin_id: plugin_id.clone(),
            command_id,
            title: plan.title.clone(),
            items: None,
        }),
        PlanOrigin::Core => None,
    };
    Ok(create_plan_job(new, plan, label))
}
