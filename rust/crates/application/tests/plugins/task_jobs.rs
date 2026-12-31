//! Plugin tasks as jobs of the coordinator.

use std::sync::Arc;

use fdash_application::jobs::{JobCoordinator, JobCoordinatorDeps, JobCoordinatorLimits};
use fdash_application::plugins::{PluginAdmin as _, PluginFileAccess, PluginTaskOutput};
use fdash_application::ports::{
    Clock as _, ExitStatus, JobRepository as _, JobScheduler as _, PlanStore as _, WorkerEvent,
    WorkerExitReason, WorkerResult,
};
use fdash_application::testing::{InMemoryRootRegistry, TestCore, test_path};
use fdash_domain::{
    ClipboardMode, ConflictPolicy, DomainError, DomainErrorCode, Job, JobId, JobReport, JobStatus,
    NewJob, PlanTemplateDraft, TemplateOperation, UserIdentity, create_draft_job,
    create_template_draft_job,
};
use fdash_json::Json;

use super::setup::Plugins;
use super::tasks::{Setup, mkdir, report, setup, task};

/// A core whose coordinator runs the tasks of `checksum` 2.0.0.
pub(crate) struct TaskJobs {
    pub(crate) core: TestCore,
    pub(crate) plugins: Plugins,
    pub(crate) coordinator: JobCoordinator,
}

impl TaskJobs {
    fn new() -> Self {
        Self::with(setup(PluginFileAccess::Read))
    }

    pub(crate) fn with(setup: Setup) -> Self {
        let Setup {
            core,
            plugins,
            tasks,
        } = setup;
        let coordinator = JobCoordinator::new(JobCoordinatorDeps {
            jobs: core.jobs.clone(),
            pool: core.workers.clone(),
            roots: Arc::new(InMemoryRootRegistry::default()),
            events: core.events.clone(),
            clock: core.clock.clone(),
            logger: core.logger.clone(),
            tasks: Arc::new(core.tasks.clone()),
            limits: JobCoordinatorLimits {
                max_concurrent: 4,
                max_concurrent_per_root: 2,
                fast_lane_slots: 2,
            },
            plugin_tasks: Some(Arc::new(tasks)),
        });
        Self {
            core,
            plugins,
            coordinator,
        }
    }

    pub(crate) fn submit(&self, job: Job) {
        self.core.run(self.coordinator.submit(job)).unwrap();
        self.core.tasks.settle();
    }

    pub(crate) fn stored(&self, id: &JobId) -> Job {
        self.core.run(self.core.jobs.get(id)).unwrap()
    }

    /// The job of a task whose plugin answered `output`.
    pub(crate) fn ended_with(&self, output: PluginTaskOutput) -> Job {
        let job = task("checksum");
        let id = job.id.clone();
        self.submit(job);
        self.end(&id, output)
    }

    /// Ends the worker of a task that runs.
    pub(crate) fn end(&self, id: &JobId, output: PluginTaskOutput) -> Job {
        let mut workers = self.core.workers.workers.all().into_iter().rev();
        let worker = workers.find(|worker| worker.request.job.id == *id).unwrap();
        worker.emit(WorkerEvent::Result(WorkerResult::Succeeded {
            result: None,
            plugin_output: Some(output),
        }));
        worker.exit(WorkerExitReason::Completed, ExitStatus::Code(0));
        self.core.tasks.settle();
        self.stored(id)
    }
}

#[test]
fn runs_a_task_with_the_installed_version_of_its_plugin_and_records_it_on_the_job() {
    let test = TaskJobs::new();
    let job = task("checksum");
    let id = job.id.clone();
    assert_eq!(job.task.as_ref().unwrap().plugin_version, "1.0.0");
    test.submit(job);
    let request = &test.core.workers.worker_for(&id).unwrap().request;
    let launch = request.plugin_task.as_ref().unwrap();
    assert_eq!(launch.plugin.version, "2.0.0");
    let stored = test.stored(&id);
    assert_eq!(stored.status, JobStatus::Running);
    for job in [&request.job, &stored] {
        assert_eq!(job.task.as_ref().unwrap().plugin_version, "2.0.0");
    }
}

#[test]
fn a_task_whose_plugin_does_not_run_waits_until_it_does() {
    let test = TaskJobs::new();
    test.core
        .run(test.plugins.manager.disable("checksum"))
        .unwrap();
    let job = task("checksum");
    let id = job.id.clone();
    // As the start of fdash finds a job that waited for its turn.
    test.core.run(test.core.jobs.save(&job)).unwrap();
    test.core.run(test.coordinator.start()).unwrap();
    test.core.tasks.settle();
    assert!(test.core.workers.workers.is_empty());
    let waits = test.stored(&id);
    assert_eq!(waits.status, JobStatus::Interrupted);
    let why = waits.error.clone().unwrap();
    assert_eq!(why.code, DomainErrorCode::PluginError);
    let details = why.details.as_ref().unwrap();
    assert_eq!(details.get("reason"), Some(&"notRunning".into()));
    assert_eq!(details.get("why"), Some(&"Disabled by the owner".into()));

    let refused = test.core.run(test.coordinator.resume(&id));
    assert_eq!(refused.unwrap_err(), why);
    assert_eq!(test.stored(&id), waits);

    test.core
        .run(test.plugins.manager.enable("checksum"))
        .unwrap();
    test.core.run(test.coordinator.resume(&id)).unwrap();
    test.core.tasks.settle();
    let runs = test.stored(&id);
    assert_eq!(runs.status, JobStatus::Running);
    assert_eq!(runs.error, None);
}

#[test]
fn stores_the_report_and_keeps_its_summary_in_the_result() {
    let test = TaskJobs::new();
    let done = test.ended_with(PluginTaskOutput {
        plan: None,
        report: Some(report(2)),
    });
    assert_eq!(done.status, JobStatus::Succeeded);
    let summary = JobReport {
        title: Some("Sizes".into()),
        rows: 2,
    };
    assert_eq!(done.result.unwrap().report, Some(summary));
    let stored = test.core.run(test.core.jobs.report(&done.id));
    assert_eq!(stored, Ok(report(2)));
}

#[test]
fn stores_a_plan_for_the_preview_and_fails_the_job_of_one_the_owner_cannot_use() {
    let test = TaskJobs::new();
    let done = test.ended_with(mkdir("/media/new"));
    assert_eq!(done.status, JobStatus::Succeeded);
    let plan = done.result.unwrap().plan_id.unwrap();
    let owner = UserIdentity::owner().id;
    let stored = test.core.run(test.core.plans.get(&plan, &owner)).unwrap();
    assert_eq!(stored.plan.title, "Make");

    let refused = TaskJobs::new().ended_with(mkdir("/nowhere/x"));
    assert_eq!(refused.status, JobStatus::Failed);
    let plan = refused.result.and_then(|result| result.plan_id);
    assert_eq!(plan, None);
}

#[test]
fn an_interrupted_task_says_after_a_restart_that_its_plugin_is_gone_until_it_is_back() {
    let test = TaskJobs::new();
    let of_removed = DomainError::new(DomainErrorCode::PluginError, "It did not run");
    let ids = ["checksum", "gone", "back"].map(|name| {
        // The last one was interrupted before and its plugin runs now.
        let (plugin_id, status, error) = match name {
            "back" => ("checksum", JobStatus::Interrupted, Some(of_removed.clone())),
            _ => (name, JobStatus::Running, None),
        };
        let id = JobId::parse(&format!("job-{name}")).unwrap();
        let running = Job {
            id: id.clone(),
            status,
            error,
            started_at: Some(1),
            ..task(plugin_id)
        };
        test.core.run(test.core.jobs.save(&running)).unwrap();
        id
    });
    test.core.run(test.coordinator.start()).unwrap();
    test.core.tasks.settle();
    let stored = ids.map(|id| test.stored(&id));
    for job in &stored {
        assert_eq!(job.status, JobStatus::Interrupted);
        assert_eq!(job.not_resumable, None);
    }
    let [runs, gone, back] = stored.map(|job| job.error.map(|error| error.message));
    assert_eq!([runs, back], [None, None]);
    let expected = "Plugin 'gone' does not run: it is not installed";
    assert_eq!(gone.as_deref(), Some(expected));
}

#[test]
fn waiting_jobs_say_the_truth_when_a_plugin_is_switched_off_and_on() {
    let test = TaskJobs::new();
    let new = |id: &str| NewJob {
        id: JobId::parse(id).unwrap(),
        owner_id: UserIdentity::owner().id,
        now: 0,
    };
    // The clipboard holds something of an archive that the plugin opens.
    let inside = [test_path("/media/a.sums//checksum.sums:/a")];
    let clipboard = create_draft_job(new("clip"), ClipboardMode::Copy, &inside, |_| true);
    let interrupted = Job {
        status: JobStatus::Interrupted,
        ..task("checksum")
    };
    let jobs = [clipboard.unwrap(), interrupted];
    for job in &jobs {
        test.core.run(test.core.jobs.save(job)).unwrap();
    }
    let told = || {
        test.core.run(test.coordinator.tell_why_jobs_wait());
        jobs.each_ref()
            .map(|job| test.stored(&job.id).error.is_some())
    };
    assert_eq!(told(), [false, false]);
    test.core
        .run(test.plugins.manager.disable("checksum"))
        .unwrap();
    assert_eq!(told(), [true, true]);
    test.core
        .run(test.plugins.manager.enable("checksum"))
        .unwrap();
    assert_eq!(told(), [false, false]);
}

#[test]
fn an_old_clipboard_does_not_become_the_newest_when_its_plugin_is_back() {
    let test = TaskJobs::new();
    let hold = |id: &str, source: &str| {
        test.core.clock.advance(100);
        let new = NewJob {
            id: JobId::parse(id).unwrap(),
            owner_id: UserIdentity::owner().id,
            now: test.core.clock.now(),
        };
        let sources = [test_path(source)];
        let draft = create_draft_job(new, ClipboardMode::Cut, &sources, |_| true).unwrap();
        // Saved directly: a new clipboard would replace the earlier one.
        test.core.run(test.core.jobs.save(&draft)).unwrap();
        draft
    };
    let old = hold("old", "/media/a.sums//checksum.sums:/a");
    let newest = hold("newest", "/media/docs/a.txt");
    let expire = || {
        let before = newest.created_at - 50;
        test.core
            .run(test.coordinator.expire_drafts(before))
            .unwrap()
    };
    test.core
        .run(test.plugins.manager.disable("checksum"))
        .unwrap();
    assert_eq!(expire(), 0);
    assert!(test.stored(&old.id).error.is_some());
    test.core
        .run(test.plugins.manager.enable("checksum"))
        .unwrap();
    test.core.run(test.coordinator.tell_why_jobs_wait());
    assert_eq!(test.stored(&old.id), old);
    // It is as old as before, so it goes now.
    assert_eq!(expire(), 1);
    assert_eq!(test.stored(&newest.id), newest);
}

#[test]
fn a_template_does_not_expire_while_its_plugin_does_not_run() {
    let test = TaskJobs::new();
    let template = PlanTemplateDraft {
        title: "Hash".into(),
        plugin_id: "checksum".to_owned(),
        plugin_version: "1.0.0".to_owned(),
        operations: vec![TemplateOperation {
            operation_id: "write".to_owned(),
            input: Json::Null,
            inputs: Vec::new(),
            declared_outputs: Vec::new(),
        }],
        conflict_policy: ConflictPolicy::Skip,
    };
    let new = NewJob {
        id: JobId::parse("draft").unwrap(),
        owner_id: UserIdentity::owner().id,
        now: test.core.clock.now(),
    };
    let draft = create_template_draft_job(new, template, None).unwrap();
    let id = draft.id.clone();
    let created_at = draft.created_at;
    let expire = |after: i64| {
        test.core.clock.advance(100);
        let before = test.core.clock.now() - after;
        test.core
            .run(test.coordinator.expire_drafts(before))
            .unwrap()
    };
    test.core.run(test.coordinator.create_draft(draft)).unwrap();
    test.core
        .run(test.plugins.manager.disable("checksum"))
        .unwrap();
    assert_eq!(expire(50), 0);
    let waits = test.stored(&id);
    assert_eq!(waits.created_at, created_at);
    let details = waits.error.unwrap().details.unwrap();
    assert_eq!(details.get("why"), Some(&"Disabled by the owner".into()));

    test.core
        .run(test.plugins.manager.enable("checksum"))
        .unwrap();
    assert_eq!(expire(50), 0);
    let again = test.stored(&id);
    assert_eq!(again.created_at, test.core.clock.now());
    assert_eq!(again.error, None);
    assert_eq!(expire(150), 0);
    assert_eq!(expire(50), 1);
}
