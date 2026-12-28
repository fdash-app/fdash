//! The plugins that a plan job runs in the sandboxes of its worker (ADR-0013).

use fdash_domain::{
    DomainError, DomainErrorCode, Job, JobDraft, Operation, OutputKind, Plan, ProviderId,
    UserIdentity, VfsPath, mount_chain,
};

use super::JobPluginDirectory;
use super::not_running::first_not_running;
use crate::ports::{PlanPlugin, PlanPluginsLaunch, StepOutput};

/// The plugins a plan job runs in its worker's sandboxes (ADR-0013): the providers of every mount its
/// paths lie in (copying out of an archive) and the plugins of its plugin operations. `None` for a plan
/// without either. `PLUGIN_ERROR` when one of them does not run, so the job never
/// runs half.
pub(super) async fn plan_plugins_launch(
    plugins: &dyn JobPluginDirectory,
    job: &Job,
) -> Result<Option<PlanPluginsLaunch>, DomainError> {
    let Some(plan) = &job.plan else {
        return Ok(None);
    };
    let needed = operation_plugins_of(plan);
    let providers = mount_providers_of_plan(plan);
    launch_of(plugins, needed, &providers, owner_of(job)).await
}

/// Every plugin the plan needs. A provider's id begins with the one of its plugin, so it is known also of a plugin that does not
/// run, whose declarations nobody has.
pub(super) fn plugins_of(plan: &Plan) -> Vec<String> {
    let operations = operation_plugins_of(plan).into_iter().map(str::to_owned);
    let mut needed: Vec<_> = operations.collect();
    for provider in mount_providers_of_plan(plan) {
        add(&mut needed, plugin_of(&provider).to_owned());
    }
    needed
}

/// Every plugin that is needed to start the draft.
pub(super) fn plugins_of_draft(draft: &JobDraft) -> Vec<String> {
    let (mut needed, providers) = match draft {
        JobDraft::Transfer(draft) => (Vec::new(), mount_providers_of(&draft.sources)),
        JobDraft::PlanTemplate(template) => {
            let operations = template.operations.iter();
            let inputs = operations.flat_map(|operation| &operation.inputs);
            (vec![template.plugin_id.clone()], mount_providers_of(inputs))
        }
    };
    for provider in providers {
        add(&mut needed, plugin_of(&provider).to_owned());
    }
    needed
}

fn plugin_of(provider: &ProviderId) -> &str {
    let id = provider.as_str();
    id.split_once('.').map_or(id, |(plugin, _)| plugin)
}

/// The providers of what the plan reads and changes.
fn mount_providers_of_plan(plan: &Plan) -> Vec<ProviderId> {
    let mut providers = Vec::new();
    for operation in &plan.operations {
        add_mount_providers(&mut providers, operation.sources());
        add_mount_providers(&mut providers, &*operation.targets());
    }
    providers
}

/// The plugins that open the archives `path` lies in, for a process that reads it; `None` for a path in no archive.
pub(crate) async fn mount_plugins_launch(
    plugins: &dyn JobPluginDirectory,
    path: &VfsPath,
    caller: &UserIdentity,
) -> Result<Option<PlanPluginsLaunch>, DomainError> {
    let providers = mount_providers_of([path]);
    launch_of(plugins, Vec::new(), &providers, caller.clone()).await
}

/// The plugins `needed` and those of the providers; `None` without any.
async fn launch_of(
    plugins: &dyn JobPluginDirectory,
    needed: Vec<&str>,
    providers: &[ProviderId],
    caller: UserIdentity,
) -> Result<Option<PlanPluginsLaunch>, DomainError> {
    if needed.is_empty() && providers.is_empty() {
        return Ok(None);
    }
    let of_providers = providers.iter().map(plugin_of);
    if let Some(error) = first_not_running(plugins, needed.iter().copied().chain(of_providers)) {
        return Err(error);
    }
    let mut needed: Vec<String> = needed.into_iter().map(str::to_owned).collect();
    let declared_providers = plugins.vfs_providers().await?;
    let declared_operations = plugins.operations().await?;
    for id in providers {
        let mut declared = declared_providers.iter();
        let found = declared.find(|provider| provider.provider_id == *id);
        let provider = found.ok_or_else(|| no_provider(id))?;
        add(&mut needed, provider.plugin_id.clone());
    }
    let launch = needed.iter().map(|plugin_id| {
        let spec = plugins.host_spec(plugin_id);
        let own_providers = declared_providers
            .iter()
            .filter(|provider| provider.plugin_id == *plugin_id);
        let own_operations = declared_operations
            .iter()
            .filter(|operation| operation.plugin_id == *plugin_id);
        Ok(PlanPlugin {
            plugin: spec?,
            providers: own_providers
                .map(|provider| provider.provider_id.clone())
                .collect(),
            operation_outputs: own_operations
                .map(|operation| {
                    (
                        operation.operation_id.clone(),
                        step_output(operation.output),
                    )
                })
                .collect(),
        })
    });
    let plugins = launch.collect::<Result<_, DomainError>>()?;
    Ok(Some(PlanPluginsLaunch { plugins, caller }))
}

/// Whom a job's plugin code acts for.
pub fn owner_of(job: &Job) -> UserIdentity {
    UserIdentity {
        id: job.owner_id.clone(),
        display_name: job.owner_id.as_str().to_owned(),
    }
}

fn no_provider(id: &ProviderId) -> DomainError {
    let message = format!("No enabled plugin opens files with '{id}'");
    DomainError::new(DomainErrorCode::PluginError, message).with_details([
        ("providerId", id.as_str().into()),
        ("reason", "unavailable".into()),
    ])
}

const fn step_output(output: OutputKind) -> StepOutput {
    match output {
        OutputKind::File => StepOutput::File,
        OutputKind::Directory => StepOutput::Directory,
    }
}

/// The plugins of the plan's operations, each once.
fn operation_plugins_of(plan: &Plan) -> Vec<&str> {
    let mut plugins = Vec::new();
    for operation in &plan.operations {
        if let Operation::Plugin(operation) = operation {
            add(&mut plugins, operation.plugin_id.as_str());
        }
    }
    plugins
}

/// Every provider one of the paths is mounted through, each once.
fn mount_providers_of<'a>(paths: impl IntoIterator<Item = &'a VfsPath>) -> Vec<ProviderId> {
    let mut providers = Vec::new();
    add_mount_providers(&mut providers, paths);
    providers
}

fn add_mount_providers<'a>(
    providers: &mut Vec<ProviderId>,
    paths: impl IntoIterator<Item = &'a VfsPath>,
) {
    for mount in paths.into_iter().flat_map(mount_chain) {
        if !providers.contains(&mount.provider_id) {
            providers.push(mount.provider_id.clone());
        }
    }
}

/// A plan names few plugins, so a list is searched faster than a set.
fn add<T: PartialEq>(items: &mut Vec<T>, item: T) {
    if !items.contains(&item) {
        items.push(item);
    }
}
