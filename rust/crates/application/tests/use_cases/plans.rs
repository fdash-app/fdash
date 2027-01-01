//! Preparing, showing and submitting plans.

use std::sync::Arc;

use fdash_application::ports::{
    Clock as _, JobRepository as _, PlanStore as _, StoredPlan, VfsProvider as _,
};
use fdash_application::testing::{FixedAccessPolicy, test_path};
use fdash_application::use_cases::PlanRequest;
use fdash_domain::{
    ConflictPolicy, DomainError, DomainErrorCode, Job, JobStatus, NewJob, Operation, Plan,
    PlanChoices, PlanId, PlanOrigin, PlanUndo, RootId, TransferKind, UndoGuard, create_plan_job,
};
use futures_util::future::join;

use super::jobs::{recorded, roots};
use super::support::{Setup, code, guest, job_id, name};

fn copy_request(sources: &[&str], target_dir: &str) -> PlanRequest {
    PlanRequest::Transfer {
        copies_beside_sources: false,
        kind: TransferKind::Copy,
        sources: sources.iter().map(|path| test_path(path)).collect(),
        target_dir: test_path(target_dir),
        conflict_policy: ConflictPolicy::Ask,
    }
}

fn prepare(test: &Setup, request: PlanRequest) -> Result<StoredPlan, DomainError> {
    test.run(test.use_cases.prepare_plan.execute(&test.owner, request))
}

/// A plan that copies both files of `/media/docs`.
fn prepared(test: &Setup) -> StoredPlan {
    let sources = ["/media/docs/a.txt", "/media/docs/b.txt"];
    prepare(test, copy_request(&sources, "/media/backup")).unwrap()
}

#[test]
fn builds_validates_and_keeps_a_copy_plan_with_its_expiry() {
    let test = recorded();
    let stored = prepared(&test);
    assert_eq!(stored.plan.operations.len(), 2);
    let first = Operation::Copy {
        from: test_path("/media/docs/a.txt"),
        to: test_path("/media/backup/a.txt"),
    };
    assert_eq!(stored.plan.operations.first(), Some(&first));
    assert_eq!(stored.expires_at, test.core.clock.now() + 30 * 60 * 1000);
    let get = |who| test.run(test.use_cases.get_plan.execute(who, &stored.plan.id));
    assert_eq!(get(&test.owner).unwrap().plan, stored.plan);
    assert_eq!(code(get(&guest())), DomainErrorCode::PlanExpired);
}

#[test]
fn refuses_missing_sources_a_target_that_is_no_folder_read_only_roots_and_cycles() {
    let test = recorded();
    let copy = |source, target| code(prepare(&test, copy_request(&[source], target)));
    let missing = copy("/media/docs/missing.txt", "/media/backup");
    assert_eq!(missing, DomainErrorCode::NotFound);
    let onto_file = copy("/media/docs/a.txt", "/media/docs/b.txt");
    assert_eq!(onto_file, DomainErrorCode::NotADirectory);
    let read_only = copy("/media/docs/a.txt", "/archive");
    assert_eq!(read_only, DomainErrorCode::ValidationError);
    let cycle = copy("/media/docs", "/media/docs");
    assert_eq!(cycle, DomainErrorCode::ValidationError);
    let folder = PlanRequest::CreateFolder {
        parent: test_path("/media/docs"),
        name: name("new"),
    };
    assert!(prepare(&test, folder).is_ok());
    let rename = PlanRequest::Rename {
        path: test_path("/media/docs/a.txt"),
        new_name: name("c.txt"),
    };
    assert!(prepare(&test, rename).is_ok());
}

fn folders(parent: &str, folders: &[&[&str]]) -> PlanRequest {
    let folder = |names: &&[&str]| names.iter().map(|text| name(text)).collect();
    PlanRequest::CreateFolders {
        parent: test_path(parent),
        folders: folders.iter().map(folder).collect(),
    }
}

#[test]
fn creates_nested_folders_in_one_plan_though_their_parents_do_not_exist_yet() {
    let test = recorded();
    let stored = prepare(&test, folders("/media/backup", &[&["x", "y"], &["z"]]));
    let made = ["/media/backup/x", "/media/backup/z", "/media/backup/x/y"];
    let made = made.map(|path| Operation::Mkdir {
        path: test_path(path),
    });
    assert_eq!(stored.unwrap().plan.operations, made);
    // A folder that exists already is kept: its mkdir is part of the plan and done when it runs.
    assert!(prepare(&test, folders("/media", &[&["backup"]])).is_ok());
}

#[test]
fn refuses_a_folder_where_a_file_of_that_name_is_a_missing_parent_and_a_denied_write() {
    let test = recorded();
    let on_file = prepare(&test, folders("/media/docs", &[&["a.txt", "sub"]]));
    assert_eq!(code(on_file), DomainErrorCode::AlreadyExists);
    let missing = prepare(&test, folders("/media/missing", &[&["x"]]));
    assert_eq!(code(missing), DomainErrorCode::NotFound);
    let denied = Setup::with(roots, |_, deps| {
        deps.access = Arc::new(FixedAccessPolicy::deny());
    });
    let refused = prepare(&denied, folders("/media/backup", &[&["x"]]));
    assert_eq!(code(refused), DomainErrorCode::PermissionDenied);
}

#[test]
fn queues_a_job_named_after_the_plan_once_even_when_submitted_twice() {
    let test = recorded();
    let id = prepared(&test).plan.id.clone();
    let submit = || {
        let choices = PlanChoices::default();
        let submitted = &test.use_cases.submit_plan;
        let submitted = submitted.execute(&test.owner, &id, &choices);
        test.run(submitted).unwrap().job
    };
    let first = submit();
    assert_eq!(first.id, job_id(id.as_str()));
    assert_eq!(
        (first.status, &first.owner_id),
        (JobStatus::Queued, &test.owner.id)
    );
    assert_eq!(submit().id, first.id);
    assert_eq!(test.core.scheduler.submitted.len(), 1);
    let gone = test.run(test.use_cases.get_plan.execute(&test.owner, &id));
    assert_eq!(code(gone), DomainErrorCode::PlanExpired);
}

#[test]
fn starts_one_job_when_the_same_plan_is_submitted_twice_at_the_same_time() {
    let test = Setup::new(roots);
    let id = prepared(&test).plan.id.clone();
    let choices = PlanChoices::default();
    let submit = || {
        let submit = &test.use_cases.submit_plan;
        submit.execute(&test.owner, &id, &choices)
    };
    let (first, second) = test.run(join(submit(), submit()));
    let job = job_id(id.as_str());
    assert_eq!(
        (first.unwrap().job.id, second.unwrap().job.id),
        (job.clone(), job.clone())
    );
    assert_eq!(test.started(), std::slice::from_ref(&job));
    assert_eq!(test.status(&job), JobStatus::Running);
}

#[test]
fn leaves_out_deselected_operations_and_refuses_wrong_indexes_and_the_plans_of_others() {
    let test = recorded();
    let id = prepared(&test).plan.id.clone();
    let stranger = guest();
    let submit = |who, excluded: &[usize]| {
        let choices = PlanChoices {
            excluded: excluded.iter().copied().collect(),
            ..PlanChoices::default()
        };
        test.run(test.use_cases.submit_plan.execute(who, &id, &choices))
    };
    assert_eq!(
        code(submit(&test.owner, &[5])),
        DomainErrorCode::ValidationError
    );
    assert_eq!(code(submit(&stranger, &[])), DomainErrorCode::PlanExpired);
    let job = submit(&test.owner, &[0]).unwrap().job;
    assert_eq!(job.plan.unwrap().operations.len(), 1);
}

#[test]
fn refuses_a_plan_that_was_started_with_other_choices() {
    let test = recorded();
    let id = prepared(&test).plan.id.clone();
    let submit = |excluded: &[usize], separated: &[usize]| {
        let choices = PlanChoices {
            excluded: excluded.iter().copied().collect(),
            separate_links: separated.iter().copied().collect(),
        };
        test.run(
            test.use_cases
                .submit_plan
                .execute(&test.owner, &id, &choices),
        )
    };
    let job = submit(&[0], &[]).unwrap().job.id;
    // What is left out separates nothing.
    assert_eq!(submit(&[0], &[0]).unwrap().job.id, job);
    for (excluded, separated) in [(&[][..], &[][..]), (&[1], &[]), (&[0], &[1])] {
        let refused = submit(excluded, separated).unwrap_err();
        assert_eq!(refused.code, DomainErrorCode::Conflict);
    }
}

#[test]
fn of_two_submissions_at_once_with_other_choices_one_is_refused() {
    let test = recorded();
    let id = prepared(&test).plan.id.clone();
    let all = PlanChoices::default();
    let some = PlanChoices {
        excluded: [0].into(),
        ..PlanChoices::default()
    };
    let submit = &test.use_cases.submit_plan;
    let (first, second) = test.run(join(
        submit.execute(&test.owner, &id, &all),
        submit.execute(&test.owner, &id, &some),
    ));
    assert_eq!([first.is_ok(), second.is_ok()], [true, false]);
}

#[test]
fn checks_the_paths_again_at_submission() {
    let mut media = None;
    let test = Setup::new(|core| {
        let roots = roots(core);
        media = roots.first().cloned();
        roots
    });
    let id = prepared(&test).plan.id.clone();
    let file = test_path("/media/docs/a.txt");
    let media = media.unwrap();
    test.run(media.remove(&file, false)).unwrap();
    let choices = PlanChoices::default();
    let submitted = &test.use_cases.submit_plan;
    let submitted = submitted.execute(&test.owner, &id, &choices);
    assert_eq!(code(test.run(submitted)), DomainErrorCode::NotFound);
}

/// The plan that takes back the job `job-0`, which moved `/media/docs/gone.txt`.
fn undo_plan(test: &Setup, undone: impl FnOnce(Job) -> Job) -> StoredPlan {
    let moved = |from: &str, to: &str, undo| Plan {
        id: PlanId::parse("undo").unwrap(),
        title: "Move".into(),
        origin: PlanOrigin::Core,
        operations: vec![Operation::Move {
            from: test_path(from),
            to: test_path(to),
        }],
        conflict_policy: ConflictPolicy::Skip,
        undo,
        shows: None,
    };
    let new = NewJob {
        id: job_id("job-0"),
        owner_id: test.owner.id.clone(),
        now: 1,
    };
    let (from, to) = ("/media/docs/gone.txt", "/media/backup/gone.txt");
    let job = Job {
        status: JobStatus::Succeeded,
        ..create_plan_job(new, Arc::new(moved(from, to, None)), None)
    };
    test.run(test.core.jobs.save(&undone(job))).unwrap();
    let undo = PlanUndo {
        job_id: job_id("job-0"),
        is_partial: false,
        guards: vec![UndoGuard {
            only_rename: true,
            ..UndoGuard::default()
        }],
        own: Vec::new(),
    };
    let plan = Arc::new(moved(to, from, Some(undo)));
    test.run(test.core.plans.put(plan, &test.owner.id))
}

fn submit(test: &Setup, plan: &StoredPlan) -> Result<Job, DomainError> {
    let (submit, choices) = (&test.use_cases.submit_plan, PlanChoices::default());
    let submitted = submit.execute(&test.owner, &plan.plan.id, &choices);
    test.run(submitted).map(|view| view.job)
}

/// Its file is gone since the preview; the worker leaves it out.
#[test]
fn an_undo_runs_with_the_label_of_its_job_and_may_miss_files() {
    let test = recorded();
    let plan = undo_plan(&test, |job| job);
    let job = submit(&test, &plan).unwrap();
    assert_eq!(job.undoes, Some(job_id("job-0")));
    let undone = test.stored(&job_id("job-0")).unwrap();
    assert_eq!(job.label, undone.label);
}

#[test]
fn an_undo_is_refused_when_its_job_was_retried_since_or_is_not_the_users() {
    let test = recorded();
    let plan = undo_plan(&test, |job| Job {
        status: JobStatus::Failed,
        retried_as: Some(job_id("job-1")),
        ..job
    });
    assert_eq!(code(submit(&test, &plan)), DomainErrorCode::Conflict);
    let test = recorded();
    let plan = undo_plan(&test, |job| Job {
        owner_id: guest().id,
        ..job
    });
    assert_eq!(code(submit(&test, &plan)), DomainErrorCode::NotFound);
}

#[test]
fn an_undo_waits_for_the_disk_of_its_job() {
    let test = recorded();
    let plan = undo_plan(&test, |job| Job {
        disks: vec![(RootId::parse("media").unwrap(), 1)],
        ..job
    });
    test.roots.put_disk("media", 2);
    let refused = submit(&test, &plan).unwrap_err();
    let details = refused.details.unwrap();
    assert_eq!(details.get("reason"), Some(&"otherDisk".into()));
    test.roots.put_disk("media", 1);
    submit(&test, &plan).unwrap();
}
