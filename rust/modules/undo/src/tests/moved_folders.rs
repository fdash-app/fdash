//! A folder goes back in one go only without what others did in it since.

use std::collections::BTreeSet;

use fdash_domain::{ConflictPolicy, Job, JobId, JobStatus};

use super::operations::{copy, delete, mkdir, mv, rename, write};
use super::previews::{NOTHING, goes_back, preview_after, stays, world};
use super::worker_reports::Cut;
use super::world::World;

#[test]
fn a_folder_with_something_newer_in_it_stays() {
    let operations = vec![mv("/media/Docs", "/media/out/Docs")];
    let (.., preview) = preview_after(operations, |world| {
        world.put("/media/out/Docs/sub/new", "new");
    });
    assert!(preview.plan.is_none());
    assert_eq!(stays(&preview), ["/media/out/Docs folderChanged"]);
}

/// The worker of the job ended after the folder had moved, and the user put a file in it.
fn worked_while_the_job_was_down() -> (World, JobId) {
    let world = world();
    let operations = vec![rename("/media/Docs", "Papers"), mkdir("/media/new")];
    let id = world.new_job("j1", operations, ConflictPolicy::Skip);
    let cut = Cut {
        at: 2,
        arrives: true,
    };
    world.run_while(&id, Some(cut), || world.put("/media/Papers/mine", "mine"));
    (world, id)
}

#[test]
fn a_folder_with_something_newer_than_its_own_step_stays() {
    let (world, id) = worked_while_the_job_was_down();
    let preview = world.preview(&id);
    assert_eq!(goes_back(&preview), ["delete /media/new"]);
    assert_eq!(stays(&preview), ["/media/Papers folderChanged"]);
}

/// A job that was interrupted ends when the user cancels it, which may be a day later.
#[test]
fn what_the_user_did_before_they_cancelled_an_interrupted_job_keeps_its_folder() {
    let world = world();
    let id = world.job("j1", vec![rename("/media/Docs", "Papers")]);
    world.put("/media/Papers/mine", "mine");
    let job = world.stored(&id);
    world.save(&Job {
        status: JobStatus::Cancelled,
        finished_at: job.finished_at.map(|at| at + 3_600_000),
        ..job
    });
    let preview = world.preview(&id);
    assert_eq!(goes_back(&preview), NOTHING);
    assert_eq!(stays(&preview), ["/media/Papers folderChanged"]);
}

#[test]
fn without_the_times_of_steps_nothing_newer_than_the_start_of_the_job_goes_along() {
    let (world, id) = worked_while_the_job_was_down();
    world.forget_times(&id);
    assert_eq!(stays(&world.preview(&id)), ["/media/Papers folderChanged"]);
    let world = self::world();
    let id = world.job("j1", vec![rename("/media/Docs", "Papers")]);
    world.forget_times(&id);
    assert_eq!(stays(&world.preview(&id)), NOTHING);
}

/// What the job did in a folder after it had moved that is no work of others, also where it stays.
#[test]
fn what_the_job_itself_did_in_a_moved_folder_does_not_keep_it() {
    let world = world();
    let operations = vec![
        rename("/media/Docs", "Papers"),
        write("/media/Papers/note", "written"),
        mv("/media/one", "/media/Papers/sub/one"),
        mkdir("/media/Papers/more"),
        copy("/media/two", "/media/Papers/two"),
        delete("/media/Papers/a"),
    ];
    let id = world.job("j1", operations);
    let preview = world.preview(&id);
    let expected = [
        "delete /media/Papers/more",
        "move /media/Papers/sub/one /media/one",
        "delete /media/Papers/note",
        "rename /media/Papers Docs",
    ];
    assert_eq!(goes_back(&preview), expected);
    // The written note stays, because the user says so, and goes along.
    let (_, outcome) = world.undo_without(&preview, BTreeSet::from([2]), None, || {});
    assert_eq!(outcome.result.warnings, None);
    let tree = world.tree();
    assert!(tree.contains_key("/media/Docs/note") && tree.contains_key("/media/Docs/two"));
}

#[test]
fn a_file_of_the_job_that_the_user_changed_keeps_the_moved_folder_it_is_in() {
    let operations = vec![
        rename("/media/Docs", "Papers"),
        write("/media/Papers/note", "written"),
    ];
    let (.., preview) = preview_after(operations, |world| world.edit("/media/Papers/note", "mine"));
    assert_eq!(goes_back(&preview), NOTHING);
    let expected = ["/media/Papers/note changed", "/media/Papers folderChanged"];
    assert_eq!(stays(&preview), expected);
}

/// Moving a file keeps its time, so only the time of the folder tells of it.
#[test]
fn an_old_file_that_the_user_put_in_a_moved_folder_after_the_job_keeps_the_folder() {
    let operations = vec![
        rename("/media/Docs", "Papers"),
        write("/media/Papers/note", "written"),
    ];
    let (.., preview) = preview_after(operations, |world| {
        world.rename("/media/two", "/media/Papers/two").unwrap();
    });
    assert_eq!(goes_back(&preview), ["delete /media/Papers/note"]);
    assert_eq!(stays(&preview), ["/media/Papers folderChanged"]);
}
