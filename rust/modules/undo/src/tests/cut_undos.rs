//! What an undo leaves that ended in the middle, when the user cancels it instead of letting it go on.

use std::collections::BTreeSet;

use fdash_application::testing::test_path;
use fdash_domain::{ConflictPolicy, Job, JobId, JobStatus, aside_name};

use super::operations::{mkdir, write};
use super::previews::{NOTHING, goes_back, stays, world};
use super::worker_reports::Cut;
use super::world::{MINUTE_MS, World};
use crate::rules::UndoPreview;

/// Submits the undo of a preview, whose worker ends at `cut`, and cancels the job that was interrupted by that.
fn cancelled_undo(world: &World, preview: &UndoPreview, cut: Cut) -> JobId {
    let id = world.submit(preview, BTreeSet::new());
    let job = world.stored(&id);
    let started_at = Some(world.deps.clock.now());
    let plan = job.plan.clone().unwrap();
    assert!(world.attempt(&id, &plan, Some(cut), false).is_none());
    world.clock.advance(MINUTE_MS);
    world.save(&Job {
        status: JobStatus::Cancelled,
        started_at,
        finished_at: Some(world.deps.clock.now()),
        keeps_marks: true,
        ..job
    });
    id
}

/// The undo of a job that wrote a note, cancelled after its worker had given the note its other name.
fn cancelled_with_a_note_aside(saved: Option<&str>) -> (World, JobId, JobId, String) {
    let world = world();
    let id = world.job("j1", vec![write("/media/note", "written")]);
    let recorded = Cut {
        at: 1,
        arrives: true,
    };
    let undo = cancelled_undo(&world, &world.preview(&id), recorded);
    // As a worker leaves it that ends right after its rename.
    if let Some(saved) = saved {
        world.edit("/media/note", saved);
    }
    let aside = format!("/media/{}", aside_name(&undo, 0));
    world.rename("/media/note", &aside).unwrap();
    (world, id, undo, aside)
}

#[test]
fn the_undo_of_a_cut_undo_gives_the_file_its_name_back_whatever_it_holds() {
    for (saved, expected) in [(None, "written"), (Some("the user's"), "the user's")] {
        let (world, _, undo, aside) = cancelled_with_a_note_aside(saved);
        let preview = world.preview(&undo);
        assert_eq!(goes_back(&preview), [format!("rename {aside} note")]);
        assert_eq!(stays(&preview), NOTHING);
        let (_, outcome) = world.undo(&preview, None);
        assert_eq!(outcome.result.warnings, None);
        let tree = world.tree();
        assert!(tree["/media/note"].ends_with(expected), "{tree:?}");
        assert!(!tree.contains_key(&aside));
    }
}

#[test]
fn the_file_of_a_cut_undo_replaces_nothing_and_is_named() {
    let (world, _, undo, aside) = cancelled_with_a_note_aside(Some("the user's"));
    world.put("/media/note", "newer");
    let preview = world.preview(&undo);
    assert!(preview.plan.is_none());
    assert_eq!(stays(&preview), [format!("{aside} nameTaken")]);
    let to = preview.left_out.first().and_then(|left| left.to.clone());
    assert_eq!(to, Some(test_path("/media/note")));
}

#[test]
fn a_new_undo_of_the_job_names_the_file_that_a_cut_one_left() {
    let (world, id, _, aside) = cancelled_with_a_note_aside(None);
    let preview = world.preview(&id);
    assert!(preview.plan.is_none());
    assert_eq!(stays(&preview), [format!("{aside} uncertain")]);
    // That of another job is no business of this one.
    let other = world.job("j2", vec![write("/media/other", "written")]);
    world.remove("/media/other");
    assert_eq!(stays(&world.preview(&other)), ["/media/other gone"]);
}

/// The clock of a disk goes in steps, so what the job made can be older than its start.
#[test]
fn a_folder_that_only_a_killed_worker_knew_of_is_named_also_by_a_late_clock() {
    for (late, left) in [(2, &["/media/new uncertain"][..]), (3_600_000, &[])] {
        let world = world();
        world.put_folder("/media/new");
        let made_at = world.modified("/media/new");
        let id = world.new_job("j1", vec![mkdir("/media/new")], ConflictPolicy::Skip);
        world.save(&Job {
            status: JobStatus::Cancelled,
            started_at: Some(made_at + late),
            finished_at: Some(made_at + late + 1),
            keeps_marks: true,
            ..world.stored(&id)
        });
        assert_eq!(stays(&world.preview(&id)), left);
    }
}
