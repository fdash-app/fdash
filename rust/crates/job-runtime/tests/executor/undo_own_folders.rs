//! Folders that an undo makes itself, and folders of the user at the same places: a path alone never says whose one is.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use fdash_domain::{Operation, Plan};
use fdash_job_runtime::executor::ExecutionOutcome;

use crate::support::{
    Call, Env, Kill, KillableJob, LocalEnv, Place, Records, When, kills_of, mkdir, mv, rename,
    seed_kill_files,
};
use crate::undo_of_a_job::{later, run_undo, undo_on};

const BEFORE_THE_FIRST: Kill = Kill {
    at: 1,
    when: When::Before,
};

/// The clock of a disk goes in steps. A folder made within the step in which another one was made and removed can have its
/// number and creation time on ext4; then nothing tells them apart (file-jobs.md).
const CLOCK_STEP: Duration = Duration::from_millis(50);

/// A folder that the undo has to make again before it can take the move back, and removes at the end.
fn made_and_moved() -> [Operation; 2] {
    [mkdir("/media/new"), mv("/media/new", "/backup/new")]
}

fn told(outcome: &ExecutionOutcome) -> String {
    format!("{:?}", outcome.result.warnings)
}

/// The user's own empty folder at `folder`, whatever empty one is or was there.
fn put_theirs(folder: &PathBuf) {
    if folder.exists() {
        fs::remove_dir(folder).unwrap();
    }
    std::thread::sleep(CLOCK_STEP);
    fs::create_dir(folder).unwrap();
}

fn undo_plan(place: &LocalEnv, job: &KillableJob, plan: &Plan) -> Plan {
    Records::of(place, job, &plan.operations).undo_plan(later())
}

#[test]
fn a_folder_the_user_makes_where_a_killed_undo_was_about_to_make_one_stays() {
    let place = LocalEnv::apart();
    seed_kill_files(&place);
    let undo = undo_on(&place, &made_and_moved());
    let mut job = KillableJob::of_plan(&place, undo, None);
    assert!(job.run(Some(BEFORE_THE_FIRST)).is_none());
    let theirs = place.path("media", "new");
    assert!(!theirs.exists(), "not made yet");
    put_theirs(&theirs);
    let outcome = job.run(None).expect("not killed");
    assert!(theirs.exists(), "{outcome:?}");
    assert!(told(&outcome).contains("/media/new"), "{outcome:?}");
}

#[test]
fn a_folder_the_user_puts_in_place_of_the_undos_own_stays_wherever_it_was_killed() {
    let place = LocalEnv::apart();
    let mut plain = KillableJob::of_plan(&place, undo_on(&place, &made_and_moved()), None);
    plain.run(None).expect("not killed");
    let mut replaced = 0;
    for kill in kills_of(plain.changes()) {
        let place = LocalEnv::apart();
        let undo = undo_on(&place, &made_and_moved());
        let mut job = KillableJob::of_plan(&place, undo, None);
        assert!(job.run(Some(kill)).is_none(), "{kill:?}");
        let theirs = place.path("media", "new");
        replaced += usize::from(theirs.exists());
        put_theirs(&theirs);
        let outcome = job.run(None).expect("not killed");
        assert!(theirs.exists(), "{kill:?}: {outcome:?}");
    }
    assert!(replaced > 0);
}

/// The undo of the job while the user puts a folder of their own in place of the undo's at `path`, right after its first
/// removal.
fn replaced_while_it_runs(path: &'static str, job: &[Operation]) -> (Env, ExecutionOutcome) {
    let place = Env::new(100_000);
    place.put_folder("media", "/Docs");
    let undo = undo_on(&place, job);
    let (user, is_done) = (place.clone(), AtomicBool::new(false));
    let hooked = place.hooked(move |moment| {
        if (moment.call, moment.when) == (Call::Remove, When::After)
            && !is_done.swap(true, Ordering::SeqCst)
        {
            user.remove(path);
            user.put_folder("media", path.strip_prefix("/media").unwrap());
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    (place, outcome)
}

#[test]
fn a_folder_the_user_puts_in_place_of_the_undos_own_while_it_runs_is_neither_removed_nor_moved() {
    let renamed = [
        rename("/media/Docs", "Papers"),
        mv("/media/Papers", "/backup/Papers"),
    ];
    let removed = "nothing proves that it is what the job left there";
    let moved =
        "nothing proves that this folder is still the undo's own. Move by hand what is in it";
    for (theirs, job, why) in [
        ("/media/new", made_and_moved(), removed),
        ("/media/Papers", renamed, moved),
    ] {
        let (place, outcome) = replaced_while_it_runs(theirs, &job);
        let is_there = place.media.exists(theirs.strip_prefix("/media").unwrap());
        assert!(is_there, "{outcome:?}");
        let expected = format!("{why}: {theirs}");
        assert!(told(&outcome).contains(&expected), "{outcome:?}");
    }
}

/// The undo of an undo is an undo too: it is killed before it makes the folder again, the user makes it, it goes on and is
/// taken back itself.
#[test]
fn a_folder_of_the_user_that_an_undo_found_is_not_removed_by_the_undo_of_that() {
    let place = LocalEnv::new();
    let first = undo_on(&place, &[mkdir("/media/Trip")]);
    let mut undo = KillableJob::of_plan(&place, first.clone(), None);
    undo.run(None).expect("not killed");
    let theirs = place.path("media", "Trip");
    if theirs.exists() {
        // A disk that keeps no creation times: the undo does not know the folder either, and says so.
        assert!(!place.keeps_births());
        return;
    }
    let second = undo_plan(&place, &undo, &first);
    let mut again = KillableJob::of_plan(&place, second.clone(), None);
    assert!(again.run(Some(BEFORE_THE_FIRST)).is_none());
    put_theirs(&theirs);
    again.run(None).expect("not killed");
    let last = undo_plan(&place, &again, &second);
    assert_eq!(last.operations, [], "nothing says whose folder it is");
    let outcome = run_undo(&place, last);
    assert!(theirs.exists(), "{outcome:?}");
}
