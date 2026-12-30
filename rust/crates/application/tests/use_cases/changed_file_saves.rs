//! Saves of a changed file: nobody else's change is written over, and whatever happens the text is saved or still kept.

use std::sync::Arc;

use async_trait::async_trait;
use fdash_application::ChangedFileEnd;
use fdash_application::NotSavedReason as Reason;
use fdash_application::plugins::PluginChanges;
use fdash_application::ports::{
    AccessAction, AccessPolicy, AccessResource, ChangedFile, ExitStatus, PlanStore as _,
    VfsProvider, WorkerEvent, WorkerExitReason, WorkerResult,
};
use fdash_application::testing::others_go_on;
use fdash_application::use_cases::{SaveOutcome, SaveRequest};
use fdash_domain::{
    ConflictPolicy, DomainError, DomainErrorCode, Job, JobId, JobStatus, JobStep, JobStepStatus,
    Operation, PlanChoices, PlanOrigin, StepRef, UserIdentity,
};
use futures_util::future::join;

use super::changed_files::{Editing, IN_ROOT, PLUGIN, reason, typed};
use super::support::detail;

const DONE: JobStepStatus = JobStepStatus::Done;
const SKIPPED: JobStepStatus = JobStepStatus::Skipped;

fn stored(editing: &Editing, id: &JobId) -> Job {
    editing.test.run(editing.jobs().get(id)).unwrap()
}

fn done_step() -> JobStep {
    JobStep {
        seq: 1,
        operation_index: 0,
        step_ref: StepRef::new(0, &[]),
        source: None,
        target: None,
        status: DONE,
        bytes: 0,
        error_code: None,
        ending: None,
        made: None,
        ended_at: None,
    }
}

/// The core stopped before it heard of the end of the job, which its next start took for interrupted.
fn interrupt(editing: &Editing, id: &JobId) {
    let job = Job {
        status: JobStatus::Interrupted,
        ..stored(editing, id)
    };
    let jobs = editing.jobs();
    editing.test.run(jobs.save(&job)).unwrap();
}

#[test]
fn a_save_writes_the_text_by_a_job_and_nothing_is_kept_any_more() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let id = editing.save_job(&file, 1);
    assert_eq!(editing.on_disk().as_deref(), Some("abc"));
    let plan = stored(&editing, &id).plan.unwrap();
    let plugin_id = PLUGIN.to_owned();
    assert_eq!(plan.origin, PlanOrigin::Plugin { plugin_id });
    assert_ne!(plan.conflict_policy, ConflictPolicy::Overwrite);
    let [Operation::EditFile(edit)] = plan.operations.as_slice() else {
        panic!("not an edit");
    };
    // The job compares the whole of the old file.
    assert_eq!((edit.expected.size, edit.expected.parts.len()), (3, 1));
    assert_eq!(edit.expected.parts[0].length, 3);
    let _ = editing.told();
    editing.work(&id);
    assert_eq!(editing.on_disk().as_deref(), Some("abcd"));
    assert_eq!(editing.kept(&file), None);
    let told = editing.told();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].saved_up_to, Some(1));
    assert_eq!(told[0].ended, Some(ChangedFileEnd::Saved));
}

#[test]
fn what_is_typed_during_a_save_stays_and_is_saved_next() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let first = editing.save_job(&file, 1);
    assert_eq!(editing.add(&file, vec![typed(2, 4, "e")]), Ok(2));
    let _ = editing.told();
    editing.work(&first);
    assert_eq!(editing.on_disk().as_deref(), Some("abcd"));
    let told = editing.told();
    assert_eq!((told[0].saved_up_to, told[0].ended), (Some(1), None));
    let kept = editing.kept(&file).unwrap();
    assert_eq!((kept.original.step, kept.original.size), (1, 4));
    assert_eq!((kept.last_step, kept.steps_bytes), (2, 65));
    assert_eq!(editing.text(&file), "abcde");
    // The batch with the saved step comes once more.
    let again = vec![typed(1, 3, "d"), typed(2, 4, "e"), typed(3, 5, "f")];
    assert_eq!(editing.add(&file, again), Ok(3));
    editing.work(&editing.save_job(&file, 3));
    assert_eq!(editing.on_disk().as_deref(), Some("abcdef"));
    assert_eq!(editing.kept(&file), None);
}

#[test]
fn the_same_save_again_is_the_same_job_and_a_later_one_waits() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
    let first = editing.save_job(&file, 1);
    assert_eq!(editing.save_job(&file, 1), first);
    assert_eq!(reason(editing.save(&file, 2)), "saving");
    assert_eq!(editing.test.core.workers.workers.len(), 1);
    // Nor can the text go away under the job.
    let discard = &editing.test.use_cases.discard_changed_file;
    let discarded = discard.execute(&editing.test.owner, &file.id, None, None);
    assert_eq!(reason(editing.test.run(discarded)), "saving");
    editing.work(&first);
    assert_eq!(editing.save(&file, 1), Ok(SaveOutcome::Saved));
    editing.work(&editing.save_job(&file, 2));
    assert_eq!(editing.on_disk().as_deref(), Some("abcde"));
}

#[test]
fn saves_no_step_that_is_not_kept() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let error = editing.save(&file, 2).unwrap_err();
    assert_eq!(detail(&error, "lastStep"), "1");
    assert_eq!(reason::<()>(Err(error)), "stepMissing");
}

#[test]
fn a_job_that_succeeds_without_writing_leaves_everything_unsaved() {
    use DomainErrorCode as Code;
    let cases = [
        (Some(Code::Conflict), Reason::Changed),
        (Some(Code::PermissionDenied), Reason::ReadOnly),
        (Some(Code::NotFound), Reason::Gone),
        (Some(Code::IoError), Reason::InUse),
        (Some(Code::Unsupported), Reason::Failed),
        (None, Reason::Changed),
    ];
    for (code, expected) in cases {
        let editing = Editing::new();
        let file = editing.keep(vec![typed(1, 3, "d")]);
        let id = editing.save_job(&file, 1);
        let _ = editing.told();
        editing.end(&id, SKIPPED, code);
        assert_eq!(stored(&editing, &id).status, JobStatus::Succeeded);
        assert_eq!(editing.not_saved(), [expected], "{code:?}");
        assert_eq!(editing.text(&file), "abcd");
        assert_eq!(editing.kept(&file).unwrap().saving, None);
        assert_eq!(editing.on_disk().as_deref(), Some("abc"));
        // Another try is a new job.
        assert_ne!(editing.save_job(&file, 1), id);
    }
}

#[test]
fn a_failed_job_leaves_everything_unsaved() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let id = editing.save_job(&file, 1);
    let worker = editing.test.core.workers.worker_for(&id).unwrap();
    let error = DomainError::new(DomainErrorCode::NoSpace, "The disk is full");
    worker.emit(WorkerEvent::Result(WorkerResult::Failed {
        result: None,
        error: Some(error),
    }));
    worker.exit(WorkerExitReason::Completed, ExitStatus::Code(1));
    editing.test.core.tasks.settle();
    assert_eq!(editing.not_saved(), [Reason::NoSpace]);
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn a_change_of_somebody_else_is_never_written_over() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let media = &editing.test.core.media;
    // Of the same length, and with the same time.
    media.edit_file(IN_ROOT, "abX");
    let error = editing.save(&file, 1).unwrap_err();
    assert_ne!(detail(&error, "sha256"), "");
    assert_eq!(reason::<()>(Err(error)), "changed");
    media.edit_file(IN_ROOT, "x".repeat(600 * 1024));
    assert_eq!(reason(editing.save(&file, 1)), "changed");
    media.edit_file(IN_ROOT, "abX");
    assert!(editing.test.core.workers.workers.is_empty());
    assert_eq!(editing.on_disk().as_deref(), Some("abX"));
    assert_eq!(editing.text(&file), "abcd");
    // The file is the old one again.
    media.edit_file(IN_ROOT, "abc");
    editing.work(&editing.save_job(&file, 1));
    assert_eq!(editing.on_disk().as_deref(), Some("abcd"));
}

#[test]
fn a_file_that_is_gone_is_made_again_and_one_that_appears_meanwhile_stays() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let media = &editing.test.core.media;
    let path = &file.path;
    editing
        .test
        .run(VfsProvider::remove(&**media, path, false))
        .unwrap();
    let id = editing.save_job(&file, 1);
    let plan = stored(&editing, &id).plan.unwrap();
    let [Operation::WriteFile { content, .. }] = plan.operations.as_slice() else {
        panic!("not a new file");
    };
    assert_eq!(content.as_bytes(), b"abcd");
    assert_eq!(plan.conflict_policy, ConflictPolicy::Skip);
    media.seed_file(IN_ROOT, "somebody else");
    let _ = editing.told();
    editing.end(&id, SKIPPED, None);
    assert_eq!(editing.not_saved(), [Reason::Changed]);
    assert_eq!(editing.on_disk().as_deref(), Some("somebody else"));
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn a_file_that_has_the_text_already_is_saved_without_a_job() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    editing.test.core.media.edit_file(IN_ROOT, "abcd");
    assert_eq!(editing.save(&file, 1), Ok(SaveOutcome::Saved));
    assert_eq!(editing.kept(&file), None);
    assert!(editing.test.core.workers.workers.is_empty());
}

#[test]
fn a_killed_worker_that_wrote_the_file_has_saved_it() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let id = editing.save_job(&file, 1);
    editing.write(&id);
    let worker = editing.test.core.workers.worker_for(&id).unwrap();
    worker.exit(
        WorkerExitReason::Crashed,
        ExitStatus::Signal("SIGKILL".to_owned()),
    );
    editing.test.core.tasks.settle();
    assert_eq!(editing.kept(&file), None);
    assert_eq!(
        editing.told().last().unwrap().ended,
        Some(ChangedFileEnd::Saved)
    );
}

#[test]
fn a_killed_worker_that_wrote_nothing_leaves_everything_unsaved() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let id = editing.save_job(&file, 1);
    let worker = editing.test.core.workers.worker_for(&id).unwrap();
    worker.exit(
        WorkerExitReason::Crashed,
        ExitStatus::Signal("SIGKILL".to_owned()),
    );
    editing.test.core.tasks.settle();
    assert_eq!(editing.not_saved().len(), 1);
    assert_eq!(editing.text(&file), "abcd");
    editing.work(&editing.save_job(&file, 1));
    assert_eq!(editing.on_disk().as_deref(), Some("abcd"));
}

fn killed_core(before: impl FnOnce(&Editing, &JobId)) -> (Editing, ChangedFile) {
    let editing = Editing::never_run();
    let file = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
    let id = editing.save_job(&file, 1);
    before(&editing, &id);
    let _ = editing.told();
    editing.test.run(editing.files.end_lost_saves());
    (editing, file)
}

#[test]
fn a_core_killed_after_the_file_was_written_finds_it_saved() {
    let (editing, file) = killed_core(|editing, id| {
        editing.write(id);
        interrupt(editing, id);
    });
    let kept = editing.kept(&file).unwrap();
    assert_eq!((kept.original.step, kept.saving), (1, None));
    assert_eq!(editing.told()[0].saved_up_to, Some(1));
    assert_eq!(editing.text(&file), "abcde");
}

#[test]
fn a_core_killed_after_the_step_was_recorded_finds_it_saved_even_if_the_file_changed_since() {
    let (editing, file) = killed_core(|editing, id| {
        editing.test.core.media.edit_file(IN_ROOT, "since then");
        let steps = [done_step()];
        let steps = editing.jobs().save_steps(id, &steps);
        editing.test.run(steps).unwrap();
        interrupt(editing, id);
    });
    assert_eq!(editing.kept(&file).unwrap().original.step, 1);
    assert_eq!(reason(editing.save(&file, 2)), "changed");
    assert_eq!(editing.text(&file), "abcde");
}

#[test]
fn a_core_killed_before_the_file_was_written_keeps_the_text_and_gives_the_job_up() {
    let (editing, file) = killed_core(interrupt);
    assert_eq!(editing.not_saved(), [Reason::Interrupted]);
    assert_eq!(editing.text(&file), "abcde");
    // It is not to be resumed later with an old text.
    let cancelled = editing.test.core.scheduler.cancelled.all();
    assert_eq!(cancelled.len(), 1);
}

#[test]
fn a_core_killed_before_the_job_was_stored_keeps_the_text() {
    let (editing, file) = killed_core(|editing, id| {
        editing.test.run(editing.jobs().delete(id)).unwrap();
    });
    assert_eq!(editing.not_saved(), [Reason::Cancelled]);
    assert_eq!(editing.text(&file), "abcde");
}

#[test]
fn a_file_that_a_lost_job_writes_late_is_saved_and_no_change_of_somebody_else() {
    let mut lost = None;
    let (editing, file) = killed_core(|editing, id| {
        interrupt(editing, id);
        lost = Some(id.clone());
    });
    editing.write(&lost.unwrap());
    assert_eq!(editing.on_disk().as_deref(), Some("abcd"));
    let id = editing.save_job(&file, 2);
    assert_eq!(editing.kept(&file).unwrap().original.step, 1);
    editing.write(&id);
    assert_eq!(editing.on_disk().as_deref(), Some("abcde"));
}

#[test]
fn a_save_that_is_previewed_waits_for_the_user() {
    let editing = Editing::with(PluginChanges::Preview, |core| core.coordinator.clone());
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let planned = |up_to| match editing.save(&file, up_to) {
        Ok(SaveOutcome::Plan(plan)) => plan.plan.id.clone(),
        other => panic!("not previewed: {other:?}"),
    };
    let first = planned(1);
    assert_eq!(planned(1), first, "the same save is the same plan");
    // Typing goes on, and the plan of the older text gives way.
    editing.add(&file, vec![typed(2, 4, "e")]).unwrap();
    let second = planned(2);
    let (test, owner) = (&editing.test, &editing.test.owner);
    let gone = test.run(test.core.plans.get(&first, &owner.id));
    assert_eq!(gone.unwrap_err().code, DomainErrorCode::PlanExpired);

    let submit = &test.use_cases.submit_plan;
    let job = test.run(submit.execute(owner, &second, &PlanChoices::default()));
    let job = job.unwrap().job.id.clone();
    editing.work(&job);
    assert_eq!(editing.on_disk().as_deref(), Some("abcde"));
    assert_eq!(editing.kept(&file), None);
}

#[test]
fn a_discarded_preview_keeps_the_text() {
    let editing = Editing::with(PluginChanges::Preview, |core| core.coordinator.clone());
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let Ok(SaveOutcome::Plan(plan)) = editing.save(&file, 1) else {
        panic!("not previewed");
    };
    let (test, owner) = (&editing.test, &editing.test.owner);
    let discard = test.use_cases.discard_plan.execute(owner, &plan.plan.id);
    test.run(discard).unwrap();
    let _ = editing.told();
    let list = &test.use_cases.list_changed_files;
    let kept = test.run(list.execute(owner)).unwrap().files;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].saving, None);
    assert_eq!(editing.not_saved(), [Reason::Cancelled]);
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn a_view_hears_of_the_end_of_a_preview_without_asking() {
    for is_discarded in [true, false] {
        let editing = Editing::with(PluginChanges::Preview, |core| core.coordinator.clone());
        let file = editing.keep(vec![typed(1, 3, "d")]);
        let Ok(SaveOutcome::Plan(plan)) = editing.save(&file, 1) else {
            panic!("not previewed");
        };
        let _ = editing.told();
        let (test, owner, id) = (&editing.test, &editing.test.owner, &plan.plan.id);
        if is_discarded {
            test.run(test.use_cases.discard_plan.execute(owner, id))
                .unwrap();
        } else {
            test.core.clock.advance(24 * 60 * 60_000);
            let submit = &test.use_cases.submit_plan;
            let refused = test.run(submit.execute(owner, id, &PlanChoices::default()));
            assert_eq!(refused.unwrap_err().code, DomainErrorCode::PlanExpired);
        }
        test.core.tasks.settle();
        assert_eq!(editing.not_saved(), [Reason::Cancelled]);
        assert_eq!(editing.kept(&file).unwrap().saving, None);
        assert_eq!(editing.text(&file), "abcd");
    }
}

#[test]
fn a_text_that_is_not_the_one_the_view_shows_is_never_written() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
    let refused = editing.save_shown(&file, 2, "abcd");
    assert_eq!(reason(refused), "textDiffers");
    assert_eq!(editing.kept(&file).unwrap().saving, None);
    assert_eq!(editing.on_disk().as_deref(), Some("abc"));
    // It is that of the step to save, whatever came since.
    assert!(matches!(
        editing.save_shown(&file, 1, "abcd"),
        Ok(SaveOutcome::Job(_))
    ));
}

#[test]
fn neither_an_event_nor_an_error_nor_a_log_says_anything_of_the_text() {
    let secret = "correct horse battery staple";
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, secret)]);
    let outside = editing.add(&file, vec![typed(2, 9999, secret)]);
    editing.end(&editing.save_job(&file, 1), SKIPPED, None);
    editing.test.core.media.edit_file(IN_ROOT, secret);
    let refused = editing.save(&file, 1);
    let (told, logged) = (editing.told(), editing.test.core.logger.records.all());
    let said = format!("{outside:?} {refused:?} {told:?} {logged:?}");
    assert!(!said.contains("horse"), "{said}");
}

#[test]
fn a_file_that_the_disk_does_not_confirm_keeps_its_text() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let id = editing.save_job(&file, 1);
    editing.write(&id);
    let media = &editing.test.core.media;
    media.refuse_sync(true);
    let worker = editing.test.core.workers.worker_for(&id).unwrap();
    worker.exit(
        WorkerExitReason::Crashed,
        ExitStatus::Signal("SIGKILL".to_owned()),
    );
    editing.test.core.tasks.settle();
    assert_eq!(editing.not_saved(), [Reason::Failed]);
    assert_eq!(editing.text(&file), "abcd");
    // The next save finds the text in the file, which is as uncertain.
    let refused = editing.save(&file, 1).unwrap_err();
    assert_eq!(refused.code, DomainErrorCode::IoError);
    assert_eq!(editing.text(&file), "abcd");
    media.refuse_sync(false);
    assert_eq!(editing.save(&file, 1), Ok(SaveOutcome::Saved));
    assert_eq!(media.synced.all(), std::slice::from_ref(&file.path));
    assert_eq!(editing.kept(&file), None);
}

#[test]
fn an_interrupted_save_is_given_up_although_it_wrote_the_file() {
    for is_recorded in [false, true] {
        let (editing, file) = killed_core(|editing, id| {
            editing.write(id);
            if is_recorded {
                let steps = [done_step()];
                let steps = editing.jobs().save_steps(id, &steps);
                editing.test.run(steps).unwrap();
            }
            interrupt(editing, id);
        });
        assert_eq!(editing.kept(&file).unwrap().original.step, 1);
        assert_eq!(editing.test.core.scheduler.cancelled.all().len(), 1);
    }
}

#[test]
fn a_save_whose_end_cannot_be_noted_hides_no_text() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
    let id = editing.save_job(&file, 1);
    let store = &editing.test.core.changed_files;
    store.set_full(true);
    editing.work(&id);
    assert_eq!(editing.text(&file), "abcde");
    let list = &editing.test.use_cases.list_changed_files;
    let list = || editing.test.run(list.execute(&editing.test.owner));
    assert_eq!(list().unwrap().files, [editing.kept(&file).unwrap()]);
    let logged = editing.test.core.logger.records.all();
    assert_ne!(logged.len(), 0);
    store.set_full(false);
    assert_eq!(list().unwrap().files[0].original.step, 1);
}

#[test]
fn an_end_that_is_found_late_counts_as_a_use() {
    for is_written in [false, true] {
        let (editing, file) = killed_core(|editing, id| {
            if is_written {
                editing.write(id);
            }
            interrupt(editing, id);
            editing.test.core.clock.advance(1000);
        });
        let expire = || editing.test.run(editing.files.expire_unused());
        assert_eq!(expire(), 0, "{is_written}");
        editing.test.core.clock.advance(1);
        assert_eq!(expire(), 1, "{is_written}");
        assert_eq!(editing.kept(&file), None);
    }
}

#[test]
fn a_preview_that_nobody_confirms_holds_the_changes_no_longer_than_it_is_there() {
    const MINUTE: i64 = 60_000;
    for is_discarded in [true, false] {
        let editing = Editing::with(PluginChanges::Preview, |core| core.coordinator.clone());
        let file = editing.keep(vec![typed(1, 3, "d")]);
        let Ok(SaveOutcome::Plan(plan)) = editing.save(&file, 1) else {
            panic!("not previewed");
        };
        let _ = editing.told();
        let (test, owner) = (&editing.test, &editing.test.owner);
        let expire = || test.run(editing.files.expire_unused());
        if is_discarded {
            let discard = test.use_cases.discard_plan.execute(owner, &plan.plan.id);
            test.run(discard).unwrap();
        } else {
            // Housekeeping is nobody's look at the plan.
            for _ in 0..3 {
                assert_eq!(expire(), 0);
                assert!(editing.kept(&file).unwrap().saving.is_some());
                test.core.clock.advance(10 * MINUTE + 1);
            }
        }
        assert_eq!(expire(), 0);
        assert_eq!(editing.not_saved(), [Reason::Cancelled]);
        assert_eq!(editing.text(&file), "abcd");
        test.core.clock.advance(1);
        assert_eq!(expire(), 1);
    }
}

#[test]
fn a_small_limit_for_plugins_is_none_for_saves() {
    for changes in [PluginChanges::Direct, PluginChanges::Preview] {
        let editing = Editing::with_deps(
            changes,
            |core| core.coordinator.clone(),
            |deps| deps.limits.max_write_file_bytes = 1,
        );
        let file = editing.keep(vec![typed(1, 3, "defg")]);
        let job = match editing.save(&file, 1).unwrap() {
            SaveOutcome::Job(view) => view.job.id.clone(),
            SaveOutcome::Plan(plan) => {
                let submit = &editing.test.use_cases.submit_plan;
                let choices = PlanChoices::default();
                let submit = submit.execute(&editing.test.owner, &plan.plan.id, &choices);
                editing.test.run(submit).unwrap().job.id.clone()
            }
            SaveOutcome::Saved => panic!("nothing was written"),
        };
        editing.work(&job);
        assert_eq!(editing.on_disk().as_deref(), Some("abcdefg"));
    }
}

/// Lets others go on so many times whenever it is asked.
#[derive(Debug)]
struct SlowAccess(usize);

#[async_trait]
impl AccessPolicy for SlowAccess {
    async fn check(
        &self,
        _: &UserIdentity,
        _: AccessAction,
        _: AccessResource,
    ) -> Result<(), DomainError> {
        for _ in 0..self.0 {
            others_go_on().await;
        }
        Ok(())
    }
}

#[test]
fn a_plan_that_is_just_being_confirmed_gives_way_to_no_other_save() {
    for head_start in 0..12 {
        let editing = Editing::with_deps(
            PluginChanges::Preview,
            |core| core.coordinator.clone(),
            |deps| deps.access = Arc::new(SlowAccess(1)),
        );
        let file = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
        let Ok(SaveOutcome::Plan(first)) = editing.save(&file, 1) else {
            panic!("not previewed");
        };
        let (test, owner) = (&editing.test, &editing.test.owner);
        let choices = PlanChoices::default();
        let submit = &test.use_cases.submit_plan;
        let confirmed = submit.execute(owner, &first.plan.id, &choices);
        let request = SaveRequest {
            claim: file.claim.id.clone(),
            up_to: 2,
            plugin_id: PLUGIN.to_owned(),
            is_direct: false,
            shown: None,
        };
        let later = async {
            for _ in 0..head_start {
                others_go_on().await;
            }
            let save = &test.use_cases.save_changed_file;
            save.execute(owner, &file.id, request).await
        };
        let (confirmed, later) = test.run(join(confirmed, later));
        match confirmed {
            Ok(_) => assert_eq!(reason(later), "saving", "{head_start}"),
            Err(error) => {
                assert_eq!(error.code, DomainErrorCode::PlanExpired);
                assert!(later.is_ok(), "{head_start}: {later:?}");
            }
        }
    }
}
