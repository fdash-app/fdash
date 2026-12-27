//! What an undo removes, and what it says when it cannot: the second look at a file under its other name, the right word
//! for each reason, a copy it made.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use fdash_application::testing::{CreationTimes, InMemoryVfs};
use fdash_domain::{DomainError, DomainErrorCode, Plan};
use fdash_job_runtime::executor::{ExecutionOutcome, ExecutionStatus};

use crate::support::{
    Call, Env, HookedRoots, Kill, KillableJob, LocalEnv, Moment, Place, When, mkdir, mv, rename,
    write,
};
use crate::undo_of_a_job::{OLD, later, run_undo, set_aside, undo_on};

const ASIDE: &str = "/.fdash-undo-job-1-0";

fn told(outcome: &ExecutionOutcome) -> String {
    format!("{:?} {:?}", outcome.status, outcome.result.warnings)
}

/// ext4 gives a new folder the number of the one that was just removed, and its creation time is uncertain as long as
/// nothing is put in it.
#[test]
fn a_folder_of_the_user_with_the_number_of_the_one_the_job_made_stays() {
    let as_ext4 = |vfs: InMemoryVfs| vfs.with_creation_times(CreationTimes::UntilChanged);
    let place = Env::with(100_000, as_ext4, as_ext4);
    let undo = undo_on(&place, &[mkdir("/media/Trip")]);
    let made = place.stat("/media/Trip");
    place.remove("/media/Trip");
    place.put_folder("media", "/Trip");
    place.reuse_identity("/media/Trip", &made.identity.unwrap());
    assert!(made.born_uncertain && place.stat("/media/Trip").born_uncertain);
    let outcome = run_undo(&place, undo);
    assert!(place.media.exists("/Trip"), "{outcome:?}");
    assert_eq!(outcome.result.items_skipped, Some(1));

    // The one of the job goes.
    let place = Env::with(100_000, as_ext4, as_ext4);
    let undo = undo_on(&place, &[mkdir("/media/Trip")]);
    let outcome = run_undo(&place, undo);
    assert!(!place.media.exists("/Trip"), "{outcome:?}");
}

/// A disk that keeps no creation times gives the number of a removed item to the next one.
#[test]
fn nothing_is_removed_by_its_number_alone() {
    let place = Env::new(100_000);
    let mut undo = undo_on(
        &place,
        &[mkdir("/media/Trip"), write("/media/a.nfo", "text")],
    );
    let guards = undo.undo.as_mut().unwrap().guards.iter_mut();
    for mark in guards.filter_map(|guard| guard.mark.as_mut()) {
        mark.born = None;
    }
    let outcome = run_undo(&place, undo);
    assert_eq!(outcome.result.items_skipped, Some(2), "{outcome:?}");
    assert!(place.media.exists("/Trip") && place.media.exists("/a.nfo"));
}

/// Runs the undo of a job that wrote `/media/a.nfo`, with `hook` around each call of it.
fn removal(
    hook: impl Fn(&Env, Moment<'_>) -> Result<(), DomainError> + Send + Sync + 'static,
) -> (Env, ExecutionOutcome) {
    let place = Env::new(100_000);
    let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
    let user = place.clone();
    let hooked = place.hooked(move |moment| hook(&user, moment));
    let outcome = run_undo(&hooked, undo);
    (place, outcome)
}

/// A program has the file open and saves into it while its bytes are compared under its other name.
#[test]
fn a_file_that_is_saved_while_it_is_compared_under_its_other_name_stays() {
    let (place, outcome) = removal(|user, moment| {
        if (moment.call, moment.when) == (Call::Read, When::After)
            && moment.path.to_string().contains(ASIDE)
        {
            user.media.edit_file_at(ASIDE, "the user's", later());
        }
        Ok(())
    });
    let left = place.media.read_text("/a.nfo");
    assert_eq!(left.as_deref(), Some("the user's"), "{outcome:?}");
    assert_eq!(set_aside(&place), Vec::<String>::new());
}

fn refused(moment: Moment<'_>, code: DomainErrorCode) -> DomainError {
    let path = moment.path.to_string();
    let error = DomainError::new(code, format!("The disk refuses {path}"));
    error.with_details([("path", path.as_str().into())])
}

#[test]
fn a_file_that_cannot_be_read_is_not_said_to_have_changed() {
    let (place, outcome) = removal(|_, moment| match (moment.call, moment.when) {
        (Call::Read, When::Before) => Err(refused(moment, DomainErrorCode::PermissionDenied)),
        _ => Ok(()),
    });
    assert!(place.media.exists("/a.nfo"));
    let told = told(&outcome);
    assert!(
        told.contains("cannot be read") && told.contains("/media/a.nfo"),
        "{told}"
    );
    assert!(!told.contains("changed"), "{told}");
}

#[test]
fn a_file_of_the_user_with_the_other_name_stays_and_is_not_taken_for_the_written_one() {
    for content in ["theirs", "text"] {
        let place = Env::new(100_000);
        let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
        place.put_at(&format!("/media{ASIDE}"), content, OLD);
        let outcome = run_undo(&place, undo);
        assert!(place.media.exists("/a.nfo") && place.media.exists(ASIDE));
        let told = told(&outcome);
        let name =
            "another item has the name that fdash gives a file before it removes it: /media/a.nfo";
        assert!(told.contains(name), "{told}");
    }
}

/// The disk refuses to remove the file, but gives it its name back.
#[test]
fn a_removal_that_fails_names_the_file_by_its_own_name() {
    let (place, outcome) = removal(|_, moment| match (moment.call, moment.when) {
        (Call::Remove, When::Before) => Err(refused(moment, DomainErrorCode::PermissionDenied)),
        _ => Ok(()),
    });
    assert!(place.media.exists("/a.nfo"));
    let ExecutionStatus::Failed(error) = &outcome.status else {
        panic!("{outcome:?}");
    };
    assert_eq!(error.code, DomainErrorCode::PermissionDenied);
    assert_eq!(error.message, "The disk refuses /media/a.nfo");
    let path = error
        .details
        .as_ref()
        .and_then(|details| details.get("path"));
    assert_eq!(path, Some(&"/media/a.nfo".into()));
}

/// The disk goes away right after the file got its other name, and is there again for the next attempt.
#[test]
fn a_file_under_its_other_name_on_a_disk_that_went_away_is_named_and_settled_later() {
    let place = Env::new(100_000);
    let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
    let is_gone = Arc::<AtomicBool>::default();
    let goes = Arc::clone(&is_gone);
    let hooked = place.hooked(move |moment| {
        if goes.load(Ordering::SeqCst) {
            return Err(refused(moment, DomainErrorCode::IoError));
        }
        goes.store(
            (moment.call, moment.when) == (Call::Rename, When::After),
            Ordering::SeqCst,
        );
        Ok(())
    });
    let mut job = KillableJob::of_plan(&hooked, undo, None);
    let outcome = job.run(None).expect("not killed");
    assert_eq!(set_aside(&place).len(), 1);
    assert!(
        matches!(outcome.status, ExecutionStatus::Failed(_)),
        "{outcome:?}"
    );
    let told = told(&outcome);
    assert!(told.contains(ASIDE), "{told}");
    assert!(!told.contains("another item"), "{told}");

    let back = KillableJob::run(&mut job, None);
    assert!(matches!(back.unwrap().status, ExecutionStatus::Failed(_)));
    is_gone.store(false, Ordering::SeqCst);
    // Its next change is the removal.
    let outcome = job.run(None).expect("not killed");
    assert_eq!(outcome.status, ExecutionStatus::Succeeded, "{outcome:?}");
    assert_eq!(set_aside(&place), Vec::<String>::new());
    assert!(!place.media.exists("/a.nfo"));
}

/// The removal of the note changed the time of its folder, and nobody could say so.
#[test]
fn a_folder_goes_back_whole_after_a_removal_in_it_that_was_not_told() {
    let place = LocalEnv::new();
    let keeps_births = place.keeps_births();
    place.put_at("/media/dir/a.txt", "text", OLD);
    let operations = [
        rename("/media/dir", "moved"),
        write("/media/moved/a.nfo", "text"),
    ];
    let undo = undo_on(&place, &operations);
    // The clock of a disk goes in steps.
    std::thread::sleep(Duration::from_millis(50));
    let mut job = KillableJob::of_plan(&place, undo, None);
    if !keeps_births {
        // Nothing proves that the note is the job's, so none is removed on such a disk.
        let outcome = job.run(None).expect("not killed");
        assert_eq!(outcome.status, ExecutionStatus::Succeeded);
        assert!(outcome.result.items_skipped.is_some(), "{outcome:?}");
        let folders = ["dir", "moved"].map(|folder| place.path("media", folder));
        let has = |name: &str| folders.iter().any(|folder| folder.join(name).exists());
        assert!(has("a.nfo") && has("a.txt"), "{outcome:?}");
        return;
    }
    let removal = Kill {
        at: 2,
        when: When::After,
    };
    assert!(job.run(Some(removal)).is_none());
    assert!(!place.path("media", "moved/a.nfo").exists());
    let outcome = job.run(None).expect("not killed");
    assert_eq!(outcome.result.items_skipped, None, "{outcome:?}");
    assert!(place.path("media", "dir/a.txt").exists());
}

/// A file on another disk, and the undo that copies it back.
fn copied_back() -> (Env, Plan) {
    let place = Env::new(100_000);
    place.put_at("/media/a.txt", "text", OLD);
    let undo = undo_on(&place, &[mv("/media/a.txt", "/backup/a.txt")]);
    (place, undo)
}

/// Whether the copy at the old place was there before this attempt or the user saved it since, nobody knows: it stays.
#[test]
fn the_copy_of_an_earlier_attempt_stays_when_its_source_changes() {
    let (place, undo) = copied_back();
    let mut whole = KillableJob::of_plan(&place, undo, None);
    whole.run(None).expect("not killed");
    let last = Kill {
        at: whole.changes(),
        when: When::Before,
    };
    let (place, undo) = copied_back();
    let (user, is_second) = (place.clone(), Arc::<AtomicBool>::default());
    let saves = Arc::clone(&is_second);
    let hooked = place.hooked(move |moment| {
        if (moment.call, moment.when) == (Call::Sync, When::Before) && saves.load(Ordering::SeqCst)
        {
            user.put_at("/backup/a.txt", "the user's", later());
        }
        Ok(())
    });
    let mut job = KillableJob::of_plan(&hooked, undo, None);
    assert!(job.run(Some(last)).is_none());
    is_second.store(true, Ordering::SeqCst);
    let outcome = job.run(None).expect("not killed");
    assert_eq!(
        place.media.read_text("/a.txt").as_deref(),
        Some("text"),
        "{outcome:?}"
    );
    let theirs = place.backup.read_text("/a.txt");
    assert_eq!(theirs.as_deref(), Some("the user's"));
    assert!(told(&outcome).contains("/media/a.txt"));
}

/// The user saves the copy before the undo looks at what it made.
#[test]
fn a_copy_that_was_saved_before_it_was_looked_at_is_not_the_undos_own() {
    let (place, undo) = copied_back();
    let (user, renames) = (place.clone(), AtomicUsize::new(0));
    let hooked = place.hooked(move |moment| {
        let is_copy = moment.path.to_string() == "/media/a.txt";
        if is_copy
            && (moment.call, moment.when) == (Call::Rename, When::After)
            && renames.fetch_add(1, Ordering::SeqCst) == 0
        {
            user.media.edit_file_at("/a.txt", "also theirs", later());
        }
        if (moment.call, moment.when) == (Call::Sync, When::Before) {
            user.put_at("/backup/a.txt", "the user's", later());
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    let copy = place.media.read_text("/a.txt");
    assert_eq!(copy.as_deref(), Some("also theirs"), "{outcome:?}");
}

/// The user saves the file under its other name, and the disk refuses to rename it back.
#[test]
fn a_changed_file_that_cannot_get_its_name_back_is_named_with_the_error_of_the_disk() {
    let renames = AtomicUsize::new(0);
    let (place, outcome) = removal(move |user, moment| {
        if moment.call != Call::Rename {
            return Ok(());
        }
        if moment.when == When::After {
            user.media.edit_file_at(ASIDE, "the user's", later());
        } else if renames.fetch_add(1, Ordering::SeqCst) == 1 {
            return Err(refused(moment, DomainErrorCode::PermissionDenied));
        }
        Ok(())
    });
    let left = place.media.read_text(ASIDE);
    assert_eq!(left.as_deref(), Some("the user's"), "{outcome:?}");
    let ExecutionStatus::Failed(error) = &outcome.status else {
        panic!("{outcome:?}");
    };
    assert_eq!(error.code, DomainErrorCode::PermissionDenied);
    let told = told(&outcome);
    assert!(
        told.contains(ASIDE) && !told.contains("another item"),
        "{told}"
    );
}

/// Without a creation time a file of the user can have the number of the copy.
#[test]
fn a_copy_on_a_disk_that_keeps_no_creation_times_stays_and_is_named() {
    let (place, undo) = copied_back();
    let user = place.clone();
    let roots = HookedRoots::new(Arc::clone(&place.roots), move |moment| {
        if (moment.call, moment.when) == (Call::Sync, When::Before) {
            user.put_at("/backup/a.txt", "the user's", later());
        }
        Ok(())
    });
    let outcome = run_undo(
        &place.over(roots.with_entries(|entry| entry.born = None)),
        undo,
    );
    assert!(place.media.exists("/a.txt"), "{outcome:?}");
    assert!(told(&outcome).contains("/media/a.txt"), "{outcome:?}");
}
