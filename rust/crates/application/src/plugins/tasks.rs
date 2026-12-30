//! Plugin tasks as jobs: what a task runs and what becomes of its output (ADR-0024).

use std::sync::Arc;

use async_trait::async_trait;
use fdash_domain::{
    DomainError, DomainErrorCode, Job, JobId, JobLabel, JobReport, JobResult, JobStatus, JobTask,
    Plan, PlanId, PlanOrigin,
};
use fdash_json::{Json, from_integer};

use super::not_running::{first_not_running, not_running_for, not_running_for_draft};
use super::plan_plugins::{owner_of, plan_plugins_launch};
use super::{
    ArrivedPlan, CompletedTask, JobPluginDirectory, PluginFileAccess, PluginPlanDraft,
    PluginTaskOutput, PluginTaskSupport, ReportTable, TakenPlan, take_plan,
};
use crate::mounts::RootResolver;
use crate::ports::{
    AccessAction, AccessPolicy, AccessResource, Clock, JobRepository, PlanPluginsLaunch, PlanStore,
    PluginTaskLaunch, RootRegistry,
};
use crate::use_cases::PlanChecks;

/// Most rows and columns of a plugin report (brief 8.6; the contract enforces the same).
pub const MAX_REPORT_ROWS: usize = 10_000;
const MAX_REPORT_COLUMNS: usize = 32;

#[derive(Debug, Clone)]
pub struct PluginTasksDeps {
    pub plugins: Arc<dyn JobPluginDirectory>,
    pub roots: Arc<dyn RootRegistry>,
    pub resolver: RootResolver,
    pub jobs: Arc<dyn JobRepository>,
    pub plans: Arc<dyn PlanStore>,
    pub access: Arc<dyn AccessPolicy>,
    pub clock: Arc<dyn Clock>,
    /// Largest content a `writeFile` step may carry (`jobs.maxWriteFileBytes`).
    pub max_write_file_bytes: u64,
}

/// Plugin tasks as jobs (brief 8.1, 8.5, ADR-0024): which plugin code a task runs and what it may read,
/// and what becomes of its result. The plugin never changes files: its plan is stored as a pending plan
/// that the user previews and confirms, or run at once where that may be (`direct_plans.rs`), and the
/// core runs it as an ordinary plan job.
#[derive(Debug, Clone)]
pub struct PluginTasks {
    deps: PluginTasksDeps,
}

impl PluginTasks {
    pub fn new(deps: PluginTasksDeps) -> Self {
        Self { deps }
    }

    async fn launch(&self, job: &Job, task: &JobTask) -> Result<PluginTaskLaunch, DomainError> {
        let deps = &self.deps;
        let plugin_id = task.plugin_id.as_str();
        if let Some(error) = first_not_running(&*deps.plugins, [plugin_id]) {
            return Err(error);
        }
        let plugin = deps.plugins.host_spec(plugin_id)?;
        let permissions = &deps.plugins.get(plugin_id).await?.permissions;
        let caller = owner_of(job);
        let mut readable_roots = Vec::new();
        if permissions.fs == PluginFileAccess::Read {
            for root in deps.roots.list().await {
                let root_id = root.path.root_id();
                let resource = AccessResource::Root(root_id.clone());
                let action = AccessAction::Read;
                if deps.access.check(&caller, action, resource).await.is_ok() {
                    readable_roots.push(root_id.clone());
                }
            }
        }
        Ok(PluginTaskLaunch {
            plugin,
            readable_roots,
            network: permissions.network.clone(),
            caller,
        })
    }

    /// The plan of a task gets its id from the task. A task that ran again, because fdash stopped before its end was
    /// stored, finds the job that its first run started and starts no other.
    async fn settle_plan(
        &self,
        job: &Job,
        draft: PluginPlanDraft,
    ) -> Result<(JobResult, Option<Box<Job>>), DomainError> {
        let deps = &self.deps;
        let id = PlanId::parse(&format!("{}-plan", job.id))?;
        let is_started = JobResult {
            started_plan_id: Some(id.clone()),
            ..JobResult::default()
        };
        let started = deps.jobs.get(&JobId::parse(id.as_str())?).await;
        if started.is_ok_and(|started| started.owner_id == job.owner_id) {
            return Ok((is_started, None));
        }
        let plugin_id = job.task.as_ref().map(|task| task.plugin_id.clone());
        let command_id = match &job.label {
            JobLabel::Plugin { command_id, .. } => command_id.clone(),
            _ => None,
        };
        let owner = owner_of(job);
        let taken = take_plan(ArrivedPlan {
            checks: PlanChecks {
                access: &*deps.access,
                resolver: &deps.resolver,
                plugins: &*deps.plugins,
                max_write_file_bytes: deps.max_write_file_bytes,
            },
            plans: &*deps.plans,
            identity: &owner,
            is_direct: draft.is_direct,
            plan: plugin_plan(id.clone(), plugin_id.unwrap_or_default(), draft),
            command_id,
            now: deps.clock.now(),
        });
        Ok(match taken.await? {
            TakenPlan::Pending(_) => {
                let waits = JobResult {
                    plan_id: Some(id),
                    ..JobResult::default()
                };
                (waits, None)
            }
            TakenPlan::Direct(direct) => (is_started, Some(direct)),
        })
    }
}

#[async_trait]
impl PluginTaskSupport for PluginTasks {
    async fn prepare(&self, job: &Job) -> Result<PluginTaskLaunch, DomainError> {
        let task = job.task.as_ref().ok_or_else(|| {
            let message = "The job has no task";
            DomainError::new(DomainErrorCode::ValidationError, message)
                .with_details([("jobId", job.id.as_str().into())])
        })?;
        self.launch(job, task).await
    }

    async fn complete(
        &self,
        job: &Job,
        output: PluginTaskOutput,
    ) -> Result<CompletedTask, DomainError> {
        let deps = &self.deps;
        let mut result = JobResult::default();
        let mut direct = None;
        if let Some(report) = output.report {
            check_report(&report)?;
            deps.jobs.save_report(&job.id, &report).await?;
            result.report = Some(JobReport {
                rows: report.rows.len().try_into().unwrap_or(u64::MAX),
                title: report.title,
            });
        }
        if let Some(draft) = output.plan {
            let (of_plan, started) = self.settle_plan(job, draft).await?;
            result.plan_id = of_plan.plan_id;
            result.started_plan_id = of_plan.started_plan_id;
            direct = started;
        }
        Ok(CompletedTask { result, direct })
    }

    fn not_running(&self, job: &Job) -> Option<DomainError> {
        let plugins = &*self.deps.plugins;
        if let Some(task) = &job.task {
            return first_not_running(plugins, [task.plugin_id.as_str()]);
        }
        if job.status == JobStatus::Draft {
            return not_running_for_draft(plugins, job.draft.as_deref()?);
        }
        not_running_for(plugins, job.plan.as_deref()?)
    }

    async fn prepare_plan(&self, job: &Job) -> Result<Option<PlanPluginsLaunch>, DomainError> {
        plan_plugins_launch(&*self.deps.plugins, job).await
    }
}

/// The plan a plugin proposed (brief 9), with the origin `Plugin`, so a client cannot leave out its confirmation.
pub(crate) fn plugin_plan(id: PlanId, plugin_id: String, draft: PluginPlanDraft) -> Plan {
    Plan {
        id,
        title: draft.title,
        origin: PlanOrigin::Plugin { plugin_id },
        operations: draft.operations,
        conflict_policy: draft.conflict_policy,
        undo: None,
        shows: draft.shows,
    }
}

fn check_report(report: &ReportTable) -> Result<(), DomainError> {
    let rows = report.rows.len();
    if rows > MAX_REPORT_ROWS {
        let message = format!("A report may have at most {MAX_REPORT_ROWS} rows");
        let rows = Json::Number(from_integer(i64::try_from(rows).unwrap_or(i64::MAX)));
        return Err(
            DomainError::new(DomainErrorCode::PluginError, message).with_details([("rows", rows)])
        );
    }
    if !(1..=MAX_REPORT_COLUMNS).contains(&report.columns.len()) {
        let message = format!("A report has 1 to {MAX_REPORT_COLUMNS} columns");
        return Err(DomainError::new(DomainErrorCode::PluginError, message));
    }
    Ok(())
}
