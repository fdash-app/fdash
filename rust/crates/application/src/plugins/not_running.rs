//! Why a plugin that something needs does not run now: fdash refused it, it is switched off or it was removed.

use fdash_domain::{DomainError, DomainErrorCode, JobDraft, Plan, Plugin, PluginStatus};

use super::JobPluginDirectory;
use super::plan_plugins::{plugins_of, plugins_of_draft};

/// `details.reason` of these errors; the user is told `details.why` and to look at the plugins.
const NOT_RUNNING: &str = "notRunning";

/// The error of a call to a plugin that is installed and does not run. It is stored with jobs, so it names no OS path.
pub(crate) fn not_running(plugin: &Plugin) -> DomainError {
    let status = plugin.status.as_str();
    let why = match plugin.status {
        // Its reason ends with what the plugin said last, which may name anything; the list of plugins shows it.
        PluginStatus::AutoDisabled => "Disabled after repeated failures",
        _ => plugin.reason.as_deref().unwrap_or(status),
    };
    error(plugin.id.as_str(), status, why)
}

/// Why the first of these plugins that does not run does not. `None` when all of them run.
pub(super) fn first_not_running<'a>(
    plugins: &dyn JobPluginDirectory,
    ids: impl IntoIterator<Item = &'a str>,
) -> Option<DomainError> {
    let problem = |id| {
        let error = plugins.host_spec(id).err()?;
        match error.code {
            DomainErrorCode::NotFound => Some(removed(id)),
            DomainErrorCode::PluginError => Some(error),
            _ => None,
        }
    };
    ids.into_iter().find_map(problem)
}

/// [`first_not_running`] of the plugins whose operations a plan runs or in whose archives its paths lie.
pub(crate) fn not_running_for(
    plugins: &dyn JobPluginDirectory,
    plan: &Plan,
) -> Option<DomainError> {
    let needed = plugins_of(plan);
    first_not_running(plugins, needed.iter().map(String::as_str))
}

/// The same for a draft, by the operations of a template and the archives its sources lie in.
pub(crate) fn not_running_for_draft(
    plugins: &dyn JobPluginDirectory,
    draft: &JobDraft,
) -> Option<DomainError> {
    let needed = plugins_of_draft(draft);
    first_not_running(plugins, needed.iter().map(String::as_str))
}

fn removed(id: &str) -> DomainError {
    error(id, "removed", "it is not installed")
}

fn error(id: &str, status: &str, why: &str) -> DomainError {
    let message = format!("Plugin '{id}' does not run: {why}");
    DomainError::new(DomainErrorCode::PluginError, message).with_details([
        ("pluginId", id.into()),
        ("reason", NOT_RUNNING.into()),
        ("status", status.into()),
        ("why", why.into()),
    ])
}
