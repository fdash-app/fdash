//! One undo of a job at a time.

use fdash_application::ports::{ExitStatus, JobScheduler, WorkerExitReason};
use fdash_domain::{DomainError, DomainErrorCode, Job, JobStatus};
use futures_util::future::join;

use super::support::{LIMITS, TestJobs, copying, in_status, making_folder};

fn undo_of(undone: &Job, id: &str) -> Job {
    Job {
        undoes: Some(undone.id.clone()),
        ..making_folder(id)
    }
}

fn check_refused(refused: Result<Job, DomainError>) {
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, DomainErrorCode::Conflict);
    let details = refused.details.unwrap();
    assert_eq!(details.get("reason"), Some(&"undoRunning".into()));
}

#[test]
fn refuses_a_second_undo_of_a_job_until_the_first_ended() {
    let test = TestJobs::new(LIMITS);
    let (undone, other) = (copying("j1"), copying("j2"));
    let (first, second) = (undo_of(&undone, "u1"), undo_of(&undone, "u2"));
    let submit = |job: &Job| test.coordinator.submit(job.clone());
    let (one, two) = test.run(join(submit(&first), submit(&second)));
    one.unwrap();
    check_refused(two);
    // The same one again is the same job, and another job has undos of its own.
    test.run(submit(&first)).unwrap();
    test.run(submit(&undo_of(&other, "u3"))).unwrap();
    test.succeed(&first);
    test.run(submit(&second)).unwrap();
}

#[test]
fn an_interrupted_undo_may_go_on_and_so_has_not_ended() {
    let test = TestJobs::new(LIMITS);
    let undone = copying("j1");
    let first = in_status(undo_of(&undone, "u1"), JobStatus::Interrupted);
    test.seed(&[&first]);
    let second = undo_of(&undone, "u2");
    check_refused(test.run(test.coordinator.submit(second.clone())));
    test.run(test.coordinator.cancel(&first.id)).unwrap();
    test.run(test.coordinator.submit(second)).unwrap();
}

#[test]
fn refuses_the_retry_of_an_undo_while_another_one_runs() {
    let test = TestJobs::new(LIMITS);
    let undone = copying("j1");
    let failed = undo_of(&undone, "u1");
    test.submit(&[&failed]);
    test.exit(&failed, WorkerExitReason::Crashed, ExitStatus::Code(1));
    assert_eq!(test.status(&failed), JobStatus::Failed);
    let second = undo_of(&undone, "u2");
    test.submit(&[&second]);
    let retry = || test.coordinator.retry(&failed.id, undo_of(&undone, "u3"));
    check_refused(test.run(retry()));
    assert_eq!(test.stored(&failed).retried_as, None);
    test.succeed(&second);
    test.run(retry()).unwrap();
}
