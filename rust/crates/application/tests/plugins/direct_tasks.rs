//! Tasks whose plan runs without the preview (ADR-0061, 4), as jobs of the coordinator.

use fdash_application::plugins::{
    PluginAdmin as _, PluginChanges, PluginFileAccess, PluginTaskOutput,
};
use fdash_application::ports::{
    ExitStatus, JobRepository as _, JobScheduler as _, PlanStore as _, WorkerEvent,
    WorkerExitReason, WorkerResult,
};
use fdash_application::testing::test_path;
use fdash_domain::{
    DomainErrorCode, Job, JobId, JobKind, JobLabel, JobStatus, Operation, PlanId, UserIdentity,
};

use super::task_jobs::TaskJobs;
use super::tasks::{mkdir, setup_with, task};

fn tasks(changes: PluginChanges) -> TaskJobs {
    TaskJobs::with(setup_with(PluginFileAccess::Read, changes))
}

/// A plan of one folder, or of what `change` makes of it, that asks to run at once.
fn direct(path: &str, change: impl FnOnce(&mut Vec<Operation>)) -> PluginTaskOutput {
    let mut output = mkdir(path);
    if let Some(plan) = &mut output.plan {
        plan.is_direct = true;
        change(&mut plan.operations);
    }
    output
}

fn plan_job() -> JobId {
    JobId::parse("job-1-plan").unwrap()
}

impl TaskJobs {
    /// The jobs of plans that were stored.
    fn plan_jobs(&self) -> usize {
        let workers = self.core.workers.workers.all();
        let kinds = workers.iter().map(|worker| worker.request.job.kind);
        kinds.filter(|kind| *kind == JobKind::Plan).count()
    }

    /// The task ended well and its plan waits for the preview.
    fn is_previewed(&self, done: &Job) {
        assert_eq!(done.status, JobStatus::Succeeded);
        let result = done.result.as_ref().unwrap();
        assert_eq!(result.started_plan_id, None);
        let owner = UserIdentity::owner().id;
        let id = result.plan_id.as_ref().unwrap();
        assert!(self.core.run(self.core.plans.get(id, &owner)).is_ok());
        assert_eq!(self.plan_jobs(), 0);
        assert!(self.core.run(self.core.jobs.get(&plan_job())).is_err());
    }
}

#[test]
fn a_direct_plan_starts_as_the_job_that_the_task_names() {
    let test = tasks(PluginChanges::Direct);
    let of_command = JobLabel::Plugin {
        plugin_id: "checksum".to_owned(),
        command_id: Some("checksum.make".to_owned()),
        title: "Hash".into(),
        items: None,
    };
    let job = Job {
        label: of_command,
        ..task("checksum")
    };
    let id = job.id.clone();
    test.submit(job);
    let done = test.end(&id, direct("/media/new", |_| {}));
    assert_eq!(done.status, JobStatus::Succeeded);
    let result = done.result.unwrap();
    assert_eq!(result.plan_id, None, "there is nothing to review");
    let started = PlanId::parse("job-1-plan").unwrap();
    assert_eq!(result.started_plan_id, Some(started.clone()));
    let job = test.stored(&plan_job());
    assert_eq!((job.kind, job.status), (JobKind::Plan, JobStatus::Running));
    assert_eq!(job.owner_id, UserIdentity::owner().id);
    let label = JobLabel::Plugin {
        plugin_id: "checksum".to_owned(),
        command_id: Some("checksum.make".to_owned()),
        title: "Make".into(),
        items: None,
    };
    assert_eq!(job.label, label);
    let owner = UserIdentity::owner().id;
    let pending = test.core.run(test.core.plans.get(&started, &owner));
    assert_eq!(pending.unwrap_err().code, DomainErrorCode::PlanExpired);
}

#[test]
fn a_task_whose_plugin_may_not_or_whose_plan_deletes_is_previewed() {
    let test = tasks(PluginChanges::Preview);
    let done = test.ended_with(direct("/media/new", |_| {}));
    test.is_previewed(&done);
    let test = tasks(PluginChanges::Direct);
    let done = test.ended_with(direct("/media/new", |operations| {
        operations.push(Operation::Delete {
            path: test_path("/media/docs/a.txt"),
        });
    }));
    test.is_previewed(&done);
    let test = tasks(PluginChanges::Direct);
    let done = test.ended_with(mkdir("/media/new"));
    test.is_previewed(&done);
}

#[test]
fn a_permission_taken_back_or_a_plugin_switched_off_while_the_task_runs_holds_for_its_plan() {
    for is_off in [false, true] {
        let test = tasks(PluginChanges::Direct);
        let job = task("checksum");
        let id = job.id.clone();
        test.submit(job);
        let manager = &test.plugins.manager;
        let changed = if is_off {
            test.core.run(manager.disable("checksum"))
        } else {
            let preview = manager.set_changes("checksum", PluginChanges::Preview);
            test.core.run(preview)
        };
        changed.unwrap();
        let done = test.end(&id, direct("/media/new", |_| {}));
        test.is_previewed(&done);
    }
}

#[test]
fn a_direct_plan_that_fails_the_checks_fails_its_task() {
    let test = tasks(PluginChanges::Direct);
    let failed = test.ended_with(direct("/nowhere/x", |_| {}));
    assert_eq!(failed.status, JobStatus::Failed);
    assert_eq!(failed.error.unwrap().code, DomainErrorCode::NotFound);
    assert_eq!(test.plan_jobs(), 0);
}

#[test]
fn a_task_that_runs_again_after_a_stop_does_not_change_the_files_twice() {
    let test = tasks(PluginChanges::Direct);
    let done = test.ended_with(direct("/media/new", |_| {}));
    let first = test.stored(&plan_job());
    // The server stopped after it had stored the job of the plan and before it stored the end of the task.
    let interrupted = Job {
        status: JobStatus::Interrupted,
        result: None,
        finished_at: None,
        ..done
    };
    let id = interrupted.id.clone();
    test.core.run(test.core.jobs.save(&interrupted)).unwrap();
    test.core.run(test.coordinator.resume(&id)).unwrap();
    test.core.tasks.settle();
    let again = test.end(&id, direct("/media/other", |_| {}));
    assert_eq!(again.status, JobStatus::Succeeded);
    let started = again.result.unwrap().started_plan_id.unwrap();
    assert_eq!(started.as_str(), first.id.as_str());
    assert_eq!(test.plan_jobs(), 1);
    assert_eq!(test.stored(&plan_job()).plan, first.plan);
}

#[test]
fn a_cancelled_task_starts_no_plan() {
    let test = tasks(PluginChanges::Direct);
    let job = task("checksum");
    let id = job.id.clone();
    test.submit(job);
    let worker = test.core.workers.worker_for(&id).unwrap();
    let output = direct("/media/new", |_| {});
    worker.emit(WorkerEvent::Result(WorkerResult::Succeeded {
        result: None,
        plugin_output: Some(output),
    }));
    test.core.run(test.coordinator.cancel(&id)).unwrap();
    worker.exit(WorkerExitReason::KilledAfterCancel, ExitStatus::Unknown);
    test.core.tasks.settle();
    let ended = test.stored(&id);
    assert_eq!(ended.status, JobStatus::Cancelled);
    assert_eq!(test.plan_jobs(), 0);
}
