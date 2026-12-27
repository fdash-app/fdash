//! What a preview says of each thing a job did, and why something stays.

use fdash_application::testing::{FixedAccessPolicy, TestCore, test_path};
use fdash_domain::{ConflictPolicy, DomainError, Job, JobId, JobStatus, Operation};

use super::operations::{copy, delete, mkdir, mv, rename, write};
use super::worker_reports::Cut;
use super::world::World;
use crate::rules::UndoPreview;

pub(super) fn world() -> World {
    let world = World::on(&TestCore::new(FixedAccessPolicy::allow()));
    world.put("/media/one", "first");
    world.put("/media/two", "second");
    world.put("/media/Docs/a", "a");
    world.put("/media/Docs/sub/b", "b");
    world.put("/backup/one", "other");
    world
}

/// The operations of the plan, as text.
pub(super) fn goes_back(preview: &UndoPreview) -> Vec<String> {
    let Some(stored) = &preview.plan else {
        return Vec::new();
    };
    let operations = stored.plan.operations.iter();
    let text = |operation: &Operation| match operation {
        Operation::Move { from, to } => format!("move {from} {to}"),
        Operation::Rename { path, new_name } => format!("rename {path} {new_name}"),
        Operation::Mkdir { path } => format!("mkdir {path}"),
        Operation::Delete { path } => format!("delete {path}"),
        other => format!("{other:?}"),
    };
    operations.map(text).collect()
}

pub(super) fn stays(preview: &UndoPreview) -> Vec<String> {
    let left = preview.left_out.iter();
    left.map(|left| format!("{} {}", left.path, left.reason.as_str()))
        .collect()
}

pub(super) const NOTHING: [&str; 0] = [];

/// Previews the undo of a job of these operations after the user did something, and checks that the preview changed
/// nothing.
pub(super) fn preview_after(
    operations: Vec<Operation>,
    user: impl FnOnce(&World),
) -> (World, JobId, UndoPreview) {
    let world = world();
    let id = world.job("j1", operations);
    user(&world);
    let before = world.tree();
    let preview = world.preview(&id);
    assert_eq!(world.tree(), before);
    (world, id, preview)
}

#[test]
fn takes_operations_back_from_the_last_to_the_first() {
    let operations = vec![
        mkdir("/media/new"),
        mv("/media/one", "/media/new/one"),
        rename("/media/new/one", "1"),
        write("/media/new/note", "text"),
        mv("/media/two", "/backup/two"),
    ];
    let (.., preview) = preview_after(operations, |_| {});
    let expected = [
        "move /backup/two /media/two",
        "delete /media/new/note",
        "rename /media/new/1 one",
        "move /media/new/one /media/one",
        "delete /media/new",
    ];
    assert_eq!(goes_back(&preview), expected);
    assert_eq!(stays(&preview), NOTHING);
}

#[test]
fn a_changed_file_stays_and_the_others_go_back() {
    let operations = vec![
        mv("/media/one", "/media/out/one"),
        mv("/media/two", "/media/out/two"),
    ];
    let (.., preview) = preview_after(operations, |world| world.edit("/media/out/one", "mine"));
    assert_eq!(goes_back(&preview), ["move /media/out/two /media/two"]);
    assert_eq!(stays(&preview), ["/media/out/one changed"]);
    let to = preview.left_out.first().and_then(|left| left.to.clone());
    assert_eq!(to, Some(test_path("/media/one")));
}

#[test]
fn another_file_of_the_same_name_is_not_taken_for_the_moved_one() {
    let operations = vec![mv("/media/one", "/media/out/one")];
    let (.., preview) = preview_after(operations, |world| {
        world.remove("/media/out/one");
        world.put("/media/out/one", "first");
    });
    assert!(preview.plan.is_none());
    assert_eq!(stays(&preview), ["/media/out/one changed"]);
}

#[test]
fn a_file_that_is_gone_or_whose_old_name_is_taken_stays() {
    let operations = vec![
        mv("/media/one", "/media/out/one"),
        mv("/media/two", "/media/out/two"),
    ];
    let (.., preview) = preview_after(operations, |world| {
        world.remove("/media/out/one");
        world.put("/media/two", "new");
    });
    assert!(preview.plan.is_none());
    let expected = ["/media/out/two nameTaken", "/media/out/one gone"];
    assert_eq!(stays(&preview), expected);
}

#[test]
fn another_folder_of_the_same_name_is_not_said_to_have_changed() {
    let operations = vec![mv("/media/Docs", "/media/out/Docs")];
    let (.., preview) = preview_after(operations, |world| {
        world.rename("/media/out/Docs", "/media/out/Old").unwrap();
        world.put_folder("/media/out/Docs");
    });
    assert!(preview.plan.is_none());
    assert_eq!(stays(&preview), ["/media/out/Docs uncertain"]);
}

#[test]
fn a_written_file_that_changed_or_replaced_another_one_stays() {
    let world = world();
    let operations = vec![
        write("/media/one", "written"),
        write("/media/new", "written"),
    ];
    let id = world.job_with("j1", operations, ConflictPolicy::Overwrite, None);
    world.edit("/media/new", "mine");
    let preview = world.preview(&id);
    assert!(preview.plan.is_none());
    let expected = ["/media/new changed", "/media/one replacedFile"];
    assert_eq!(stays(&preview), expected);
}

#[test]
fn a_made_folder_with_something_else_in_it_stays() {
    let operations = vec![mkdir("/media/new"), mv("/media/one", "/media/new/one")];
    let (.., preview) = preview_after(operations, |world| world.put("/media/new/mine", "mine"));
    assert_eq!(goes_back(&preview), ["move /media/new/one /media/one"]);
    assert_eq!(stays(&preview), ["/media/new notEmpty"]);
}

/// The worker ended before it could tell that it had made the folder, and the next one found it.
#[test]
fn a_folder_that_only_a_killed_worker_knew_of_stays_and_is_named() {
    for (at, arrives, goes, left) in [
        (1, false, &[][..], &["/media/new uncertain"][..]),
        (1, true, &["delete /media/new"][..], &[][..]),
    ] {
        let world = world();
        let cut = Some(Cut { at, arrives });
        let id = world.job_with("j1", vec![mkdir("/media/new")], ConflictPolicy::Skip, cut);
        let preview = world.preview(&id);
        assert_eq!(
            (goes_back(&preview), stays(&preview)),
            (to_text(goes), to_text(left))
        );
    }
    // One that was there before is not the job's.
    let world = world();
    let operations = vec![
        mkdir("/media/Docs/sub"),
        mv("/media/Docs/sub/b", "/media/b"),
    ];
    let id = world.job("j1", operations);
    assert_eq!(stays(&world.preview(&id)), NOTHING);
}

fn to_text(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn a_new_folder_of_the_user_with_the_name_of_a_made_one_stays() {
    let (.., preview) = preview_after(vec![mkdir("/media/new")], |world| {
        world.make_folder_anew("/media/new");
    });
    assert!(preview.plan.is_none());
    assert_eq!(stays(&preview), ["/media/new uncertain"]);
}

#[test]
fn what_replaced_another_file_goes_back_and_is_told() {
    let world = world();
    let operations = vec![mv("/media/one", "/backup/one")];
    let id = world.job_with("j1", operations, ConflictPolicy::Overwrite, None);
    let preview = world.preview(&id);
    assert_eq!(goes_back(&preview), ["move /backup/one /media/one"]);
    assert_eq!(preview.lost_others, [0]);
}

#[test]
fn copies_and_deletes_stay_beside_what_goes_back() {
    let operations = vec![
        copy("/media/one", "/backup/copy"),
        delete("/media/two"),
        rename("/media/Docs", "Papers"),
    ];
    let (.., preview) = preview_after(operations, |_| {});
    assert_eq!(goes_back(&preview), ["rename /media/Papers Docs"]);
    let expected = ["/media/two deleted", "/backup/copy copied"];
    assert_eq!(stays(&preview), expected);
}

/// The way back of what was moved again goes over the place it was at, and stays there when it cannot.
#[test]
fn what_stays_is_known_at_its_place_by_the_steps_before() {
    let operations = vec![
        mv("/media/one", "/media/Docs/one"),
        rename("/media/Docs", "Papers"),
        mv("/media/two", "/media/Papers/two"),
    ];
    let (.., preview) = preview_after(operations, |world| world.put("/media/Docs", "mine"));
    let expected = [
        "move /media/Papers/two /media/two",
        "move /media/Papers/one /media/one",
    ];
    assert_eq!(goes_back(&preview), expected);
    assert_eq!(stays(&preview), ["/media/Papers nameTaken"]);
}

#[test]
fn an_undo_can_be_undone() {
    let (world, id, preview) = preview_after(
        vec![mkdir("/media/new"), mv("/media/one", "/media/new/one")],
        |_| {},
    );
    let done = world.tree();
    let (undo, _) = world.undo(&preview, None);
    assert_eq!(world.stored(&undo).undoes, Some(id.clone()));
    assert_eq!(world.stored(&undo).label, world.stored(&id).label);
    let again = world.preview(&undo);
    let expected = ["mkdir /media/new", "move /media/one /media/new/one"];
    assert_eq!(goes_back(&again), expected);
    world.undo(&again, None);
    assert_eq!(world.tree(), done);
}

#[test]
fn a_job_that_was_taken_back_has_nothing_left() {
    let (world, id, preview) = preview_after(vec![mv("/media/one", "/media/out/one")], |_| {});
    world.undo(&preview, None);
    let again = world.preview(&id);
    assert!(again.plan.is_none());
    assert_eq!(stays(&again), ["/media/out/one gone"]);
}

#[test]
fn an_undo_knows_whether_something_may_still_go_back() {
    let moves = || {
        vec![
            mv("/media/one", "/media/out/one"),
            mv("/media/two", "/media/out/two"),
        ]
    };
    let is_partial = |world: &World, id: &JobId| world.stored(id).undoes_partly();
    let (world, id, preview) = preview_after(moves(), |world| world.put("/media/one", "mine"));
    assert_eq!(stays(&preview), ["/media/out/one nameTaken"]);
    let (undo, _) = world.undo(&preview, None);
    assert!(is_partial(&world, &undo));
    // The place is free again: the next undo brings the rest, and what went back before does not count.
    world.remove("/media/one");
    let rest = world.preview(&id);
    assert_eq!(goes_back(&rest), ["move /media/out/one /media/one"]);
    assert_eq!(stays(&rest), ["/media/out/two gone"]);
    let (undo, _) = world.undo(&rest, None);
    assert!(!is_partial(&world, &undo));
    // What never goes back is no reason to ask again.
    let operations = vec![
        copy("/media/one", "/backup/copy"),
        mv("/media/two", "/media/out/two"),
    ];
    let (world, _, preview) = preview_after(operations, |_| {});
    let (undo, _) = world.undo(&preview, None);
    assert!(!is_partial(&world, &undo));
}

fn reason(refused: Result<UndoPreview, DomainError>) -> String {
    let details = refused.unwrap_err().details.unwrap();
    let reason = details.get("reason").unwrap().as_text().unwrap();
    reason.to_string_lossy().into_owned()
}

#[test]
fn says_why_a_job_cannot_be_undone() {
    let refused = |operations: Vec<Operation>, change: fn(Job) -> Job| {
        let world = world();
        let id = world.job("j1", operations);
        world.save(&change(world.stored(&id)));
        reason(world.try_preview(&id))
    };
    let moves = || vec![mv("/media/one", "/media/out/one")];
    let interrupted = |job| Job {
        status: JobStatus::Interrupted,
        ..job
    };
    assert_eq!(refused(moves(), interrupted), "notEnded");
    let retried = |job| Job {
        retried_as: Some(JobId::parse("j2").unwrap()),
        ..job
    };
    assert_eq!(refused(moves(), retried), "retried");
    let old = |job| Job {
        keeps_marks: false,
        ..job
    };
    assert_eq!(refused(moves(), old), "noRecords");
    let world = world();
    let id = world.job("j1", moves());
    let (undo, _) = world.undo(&world.preview(&id), None);
    world.save(&interrupted(world.stored(&undo)));
    assert_eq!(reason(world.try_preview(&id)), "undoRunning");
    let copies = vec![copy("/media/one", "/media/out/one")];
    assert_eq!(refused(copies, |job| job), "nothingToUndo");
}
