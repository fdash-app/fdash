//! Puts together what keeps the changed files.

use std::sync::Arc;

use fdash_application::InstanceConfig;
use fdash_application::changed_files::{ChangedFiles, ChangedFilesDeps};
use fdash_application::jobs::JobCoordinator;
use fdash_application::mounts::RootResolver;

use super::core::{CoreDeps, DAY_MS};

/// The kept changed files; they hear how the jobs of their saves end.
pub(super) fn changed_files(
    deps: &CoreDeps,
    config: &InstanceConfig,
    mounts: &RootResolver,
    coordinator: &Arc<JobCoordinator>,
) -> ChangedFiles {
    let files = ChangedFiles::new(ChangedFilesDeps {
        store: Arc::clone(&deps.changed_files),
        jobs: Arc::clone(&deps.jobs),
        scheduler: coordinator.clone(),
        plans: Arc::clone(&deps.plans),
        resolver: mounts.clone(),
        events: Arc::clone(&deps.events),
        clock: Arc::clone(&deps.clock),
        tasks: Arc::clone(&deps.tasks),
        logger: Arc::clone(&deps.logger),
        keep_ms: i64::from(config.changes.keep_days) * DAY_MS,
    });
    let ended = files.clone();
    coordinator.on_job_ended(Arc::new(move |job| ended.job_ended(job)));
    files
}
