//! Each doubt keeps an undo from its step: an item that is not certainly the job's, a folder that is not the undo's own,
//! another disk, a copy with other bytes.

use std::sync::Arc;

use fdash_application::testing::test_path;
use fdash_domain::{EntryKind, Operation, Plan, UndoGuard};

use crate::support::{Env, HookedRoots, Kill, KillableJob, Place, When, mkdir, mv, rename, write};
use crate::undo_of_a_job::{OLD, run_undo, undo_on};

/// The marks as a filesystem without file numbers and creation times gives them.
fn without_proofs(mut undo: Plan) -> Plan {
    let guards = undo.undo.as_mut().unwrap().guards.iter_mut();
    for mark in guards.filter_map(|guard| guard.mark.as_mut()) {
        (mark.identity, mark.born) = (None, None);
    }
    undo
}

#[test]
fn nothing_is_removed_that_is_not_certainly_what_the_job_made() {
    let place = Env::new(100_000);
    let operations = [mkdir("/media/new"), write("/media/a.nfo", "text")];
    let undo = without_proofs(undo_on(&place, &operations));
    let outcome = run_undo(&place, undo);
    assert_eq!(outcome.result.items_skipped, Some(2), "{outcome:?}");
    assert!(place.media.exists("/new") && place.media.exists("/a.nfo"));
}

/// Taking a file back loses nothing when it was the wrong one.
#[test]
fn a_folder_goes_back_only_when_it_is_certainly_the_one_and_a_file_when_nothing_speaks_against_it()
{
    let place = Env::new(100_000);
    place.put_at("/media/dir/a.txt", "text", 1);
    place.put_at("/media/b.txt", "text", 1);
    let operations = [
        rename("/media/dir", "moved"),
        rename("/media/b.txt", "c.txt"),
    ];
    let undo = without_proofs(undo_on(&place, &operations));
    let outcome = run_undo(&place, undo);
    assert_eq!(outcome.result.items_skipped, Some(1), "{outcome:?}");
    assert!(place.media.exists("/moved/a.txt") && place.media.exists("/b.txt"));
}

/// An undo of these operations, none of which knows its item.
fn unmarked(place: &Env, operations: Vec<Operation>) -> Plan {
    let mut undo = undo_on(place, &[write("/media/other", "text")]);
    undo.undo.as_mut().unwrap().guards = vec![UndoGuard::default(); operations.len()];
    Plan { operations, ..undo }
}

#[test]
fn only_a_folder_that_the_undo_made_needs_no_mark() {
    let delete = |path| Operation::Delete {
        path: test_path(path),
    };
    let place = Env::new(100_000);
    place.put_folder("media", "/theirs");
    let undo = unmarked(&place, vec![delete("/media/theirs")]);
    let outcome = run_undo(&place, undo);
    assert_eq!(outcome.result.items_skipped, Some(1), "{outcome:?}");
    assert!(place.media.exists("/theirs"));

    let own = vec![mkdir("/media/own"), delete("/media/own")];
    let undo = unmarked(&place, own);
    let outcome = run_undo(&place, undo);
    assert_eq!(outcome.result.items_skipped, None, "{outcome:?}");
    assert!(!place.media.exists("/own"));

    // Somebody made the folder again before the undo came to it.
    let both = vec![mkdir("/media/theirs"), delete("/media/theirs")];
    let undo = unmarked(&place, both);
    let outcome = run_undo(&place, undo);
    assert!(place.media.exists("/theirs"), "{outcome:?}");
}

/// What is a rename on one disk would be a copy and a removal on two.
#[test]
fn what_came_by_a_rename_is_never_copied_back() {
    let place = Env::on_one_device(100_000);
    place.put_at("/media/a.txt", "text", 1);
    let undo = undo_on(&place, &[mv("/media/a.txt", "/backup/a.txt")]);
    let roots = HookedRoots::new(Arc::clone(&place.roots), |_| Ok(()));
    let outcome = run_undo(&place.over(roots.apart()), undo);
    assert_eq!(outcome.result.items_skipped, Some(1), "{outcome:?}");
    assert!(place.backup.exists("/a.txt") && !place.media.exists("/a.txt"));
}

/// The undo copied the file back from the other disk and was killed before it removed the one there. Then a program changed
/// the copy, and kept its size and time.
#[test]
fn a_copy_of_a_killed_undo_is_compared_before_its_source_goes() {
    let place = Env::new(100_000);
    place.put_at("/media/a.txt", "text", OLD);
    let undo = undo_on(&place, &[mv("/media/a.txt", "/backup/a.txt")]);
    let mut whole = KillableJob::of_plan(&place, undo.clone(), None);
    whole.run(None).expect("not killed");
    let kill = Kill {
        at: whole.changes(),
        when: When::Before,
    };
    for (saves, expected) in [("text", None), ("mine", Some("text"))] {
        let place = Env::new(100_000);
        place.put_at("/media/a.txt", "text", OLD);
        let undo = undo_on(&place, &[mv("/media/a.txt", "/backup/a.txt")]);
        let mut job = KillableJob::of_plan(&place, undo, None);
        assert!(job.run(Some(kill)).is_none());
        assert_eq!(place.stat("/media/a.txt").kind, EntryKind::File);
        assert!(place.backup.exists("/a.txt"));
        place.media.edit_file_at("/a.txt", saves, OLD);
        let outcome = job.run(None).expect("not killed");
        let there = place.backup.read_text("/a.txt");
        assert_eq!(there.as_deref(), expected, "{saves}: {outcome:?}");
        let here = place.media.read_text("/a.txt");
        assert_eq!(here.as_deref(), Some(saves), "{outcome:?}");
    }
}
