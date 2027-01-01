//! Which jobs can be undone, and whether an item is still the one a job left.

use std::collections::BTreeSet;
use std::sync::Arc;

use fdash_domain::{
    ConflictPolicy, DomainErrorCode, Entry, EntryKind, EntryName, FileContent, ItemMark, Job,
    JobStatus, Operation, Plan, PlanOrigin, PlanUndo, Recognition, UndoGuard, aside_name, aside_of,
    create_plan_job,
};

use crate::support::{
    copy, delete, job_id, mkdir, move_to, new_job, path, plan_id, reason, rename,
};

fn entry(kind: EntryKind) -> Entry {
    Entry {
        path: path("/media/a"),
        kind,
        size: (kind == EntryKind::File).then_some(5),
        mtime_ms: 100_000,
        mode: None,
        is_hidden: false,
        symlink: None,
        shortcut: None,
        child_count: None,
        identity: Some("1:10".to_owned()),
        born: Some("7".to_owned()),
        born_uncertain: false,
        links: None,
    }
}

#[test]
fn a_file_is_certain_by_its_creation_time_or_number_and_only_likely_without_them() {
    let file = entry(EntryKind::File);
    let mark = ItemMark::of(&file);
    let with = |change: fn(&mut Entry)| {
        let mut now = file.clone();
        change(&mut now);
        mark.recognise(&now)
    };
    assert_eq!(with(|_| {}), Recognition::Certain);
    // A disk that is mounted again can get another number for all its files.
    assert_eq!(
        with(|now| now.identity = Some("2:10".to_owned())),
        Recognition::Certain
    );
    assert_eq!(with(|now| now.born = None), Recognition::Certain);
    let nothing_known: fn(&mut Entry) = |now| (now.born, now.identity) = (None, None);
    assert_eq!(with(nothing_known), Recognition::Likely);
    // Its number, but created at another time: a new file that got the number of the old one.
    assert_eq!(
        with(|now| now.born = Some("8".to_owned())),
        Recognition::Other
    );
    assert_eq!(with(|now| now.size = Some(6)), Recognition::Other);
    assert_eq!(with(|now| now.mtime_ms += 1), Recognition::Other);
    assert_eq!(
        with(|now| now.kind = EntryKind::Directory),
        Recognition::Other
    );
}

#[test]
fn nothing_with_another_number_is_certain_enough_to_be_removed() {
    for kind in [EntryKind::File, EntryKind::Directory] {
        let made = entry(kind);
        let mark = ItemMark::of(&made);
        let with = |number: Option<&str>| {
            let identity = number.map(ToOwned::to_owned);
            mark.recognise_to_remove(&Entry {
                identity,
                ..made.clone()
            })
        };
        assert_eq!(with(Some("1:10")), Recognition::Certain);
        assert_eq!(with(Some("1:11")), Recognition::Likely);
        assert_eq!(with(None), Recognition::Certain);
    }
}

/// The time of an item that was just made may be the one of its last change, so another one is only a doubt there.
#[test]
fn nothing_is_certain_enough_to_be_removed_by_its_number_alone() {
    for kind in [EntryKind::File, EntryKind::Directory] {
        let made = Entry {
            born_uncertain: true,
            ..entry(kind)
        };
        let mark = ItemMark::of(&made);
        let with = |born: Option<&str>| {
            let born = born.map(ToOwned::to_owned);
            let now = Entry {
                born,
                ..made.clone()
            };
            (mark.recognise_to_remove(&now), mark.is_same_renamed(&now))
        };
        assert_eq!(with(Some("7")), (Recognition::Certain, true));
        assert_eq!(with(Some("8")), (Recognition::Likely, false));
        assert_eq!(with(None), (Recognition::Likely, false));
    }
}

#[test]
fn the_name_of_a_file_that_is_removed_tells_the_undo_and_its_operation() {
    let of = |name: &str| aside_of(&EntryName::parse(name).unwrap());
    let job = job_id("j-1");
    assert_eq!(of(&aside_name(&job, 12)), Some((job, 12)));
    for other in ["a", ".fdash-undo-", ".fdash-undo-j1", ".fdash-undo-j1-x"] {
        assert_eq!(of(other), None, "{other}");
    }
}

#[test]
fn a_folder_is_recognised_whatever_its_time_is() {
    let folder = entry(EntryKind::Directory);
    let mark = ItemMark::of(&folder);
    let mut now = Entry {
        mtime_ms: 900_000,
        ..folder
    };
    assert_eq!(mark.recognise(&now), Recognition::Certain);
    now.born = Some("8".to_owned());
    assert_eq!(mark.recognise(&now), Recognition::Other);
}

fn job(operations: Vec<Operation>, status: JobStatus) -> Job {
    let plan = plan_of(operations, None);
    Job {
        status,
        ..create_plan_job(new_job("j1", 1), Arc::new(plan), None)
    }
}

fn plan_of(operations: Vec<Operation>, undo: Option<PlanUndo>) -> Plan {
    Plan {
        id: plan_id("p1"),
        title: "Move".into(),
        origin: PlanOrigin::Core,
        operations,
        conflict_policy: ConflictPolicy::Skip,
        undo,
        shows: None,
    }
}

fn refused(job: &Job) -> Option<(DomainErrorCode, String)> {
    let error = job.undoable_plan().err()?;
    let reason = reason(&error).unwrap_or_default().to_owned();
    // Clients say it of a job without records, and offer nothing for the others.
    let told = (reason == "noRecords").then_some(false);
    assert_eq!(job.undoable(), told);
    Some((error.code, reason))
}

#[test]
fn a_job_that_ended_can_be_undone_when_it_moved_renamed_or_made_something() {
    let write = Operation::WriteFile {
        path: path("/media/a.nfo"),
        content: FileContent::new(vec![1]),
    };
    for operation in [
        move_to("/media/a", "/media/b"),
        rename("/media/a", "b"),
        mkdir("/media/b"),
        write,
    ] {
        for status in [
            JobStatus::Succeeded,
            JobStatus::Failed,
            JobStatus::Cancelled,
        ] {
            let operations = vec![delete("/media/x"), operation.clone()];
            assert_eq!(job(operations, status).undoable(), Some(true));
        }
    }
}

#[test]
fn says_why_a_job_cannot_be_undone() {
    let moved = || vec![move_to("/media/a", "/media/b")];
    let why = |code, reason: &str| Some((code, reason.to_owned()));
    for status in [
        JobStatus::Queued,
        JobStatus::Running,
        JobStatus::Interrupted,
    ] {
        let not_ended = why(DomainErrorCode::InvalidTransition, "notEnded");
        assert_eq!(refused(&job(moved(), status)), not_ended);
    }
    let retried = Job {
        retried_as: Some(job_id("j2")),
        ..job(moved(), JobStatus::Failed)
    };
    assert_eq!(refused(&retried), why(DomainErrorCode::Conflict, "retried"));
    let old = Job {
        keeps_marks: false,
        ..job(moved(), JobStatus::Succeeded)
    };
    let unsupported = DomainErrorCode::Unsupported;
    assert_eq!(refused(&old), why(unsupported, "noRecords"));
    let stays = vec![copy("/media/a", "/media/b"), delete("/media/c")];
    let stays = job(stays, JobStatus::Succeeded);
    assert_eq!(refused(&stays), why(unsupported, "nothingToUndo"));
}

fn undo(guards: usize) -> PlanUndo {
    let guard = |index| UndoGuard {
        only_rename: index == 1,
        ..UndoGuard::default()
    };
    PlanUndo {
        job_id: job_id("j0"),
        is_partial: false,
        guards: (0..guards).map(guard).collect(),
        own: Vec::new(),
    }
}

#[test]
fn only_what_the_job_changed_itself_may_be_newer_than_a_moved_folder() {
    let at = |mtime_ms, number: &str| {
        ItemMark::of(&Entry {
            mtime_ms,
            identity: Some(number.to_owned()),
            born: None,
            ..entry(EntryKind::File)
        })
    };
    let undo = PlanUndo {
        own: vec![
            at(20, "1"),
            at(30, "1"),
            at(30, "2"),
            at(30, "3"),
            at(40, "1"),
        ],
        ..undo(1)
    };
    let is_newer = |mtime_ms, number, until| undo.is_newer(&at(mtime_ms, number), until);
    assert!(!is_newer(10, "9", Some(10)));
    assert!(is_newer(11, "9", Some(10)));
    assert!(!is_newer(30, "3", Some(10)));
    assert!(is_newer(30, "9", Some(10)));
    assert!(is_newer(31, "3", Some(10)));
    // Without a time only what the job did itself is known.
    assert!(is_newer(10, "9", None) && !is_newer(40, "1", None));
}

/// An undo that only removed folders can be undone: they are made again.
#[test]
fn an_undo_is_a_job_that_can_be_undone_too() {
    let plan = plan_of(vec![delete("/media/new")], Some(undo(1)));
    assert!(plan.requires_confirmation());
    let job = Job {
        status: JobStatus::Succeeded,
        ..create_plan_job(new_job("j1", 1), Arc::new(plan), None)
    };
    assert_eq!(job.undoes, Some(job_id("j0")));
    assert_eq!(job.undoable(), Some(true));
}

#[test]
fn an_operation_that_the_user_leaves_out_takes_its_guard_with_it() {
    let operations = vec![mkdir("/media/a"), mkdir("/media/b"), mkdir("/media/c")];
    let left = plan_of(operations, Some(undo(3))).without(&BTreeSet::from([0]));
    assert_eq!(left.operations, [mkdir("/media/b"), mkdir("/media/c")]);
    let undo = left.undo.expect("still an undo");
    assert!(undo.is_partial);
    let guards = undo.guards;
    let only_rename: Vec<_> = guards.iter().map(|guard| guard.only_rename).collect();
    assert_eq!(only_rename, [true, false]);
}
