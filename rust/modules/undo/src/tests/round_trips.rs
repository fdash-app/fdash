//! Any job followed by its undo gives back what was there, and nobody's file is lost on the way: also when the user
//! works in between, and when the worker of the job or of the undo ends anywhere.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use fdash_application::testing::{FixedAccessPolicy, TestCore, test_path};
use fdash_domain::{ConflictPolicy, Operation, VfsPath};
use proptest::collection::btree_set;
use proptest::prelude::*;
use proptest::sample::select;

use super::operations::{mkdir, mv, rename, write};
use super::previews::stays;
use super::tree::Tree;
use super::user_work::{do_work, files, work};
use super::worker_reports::Cut;
use super::world::World;

/// Few names, so that operations meet each other.
pub(super) const PLACES: &[&str] = &[
    "/media/a",
    "/media/b",
    "/media/d",
    "/media/d/a",
    "/media/d/b",
    "/media/d/e",
    "/media/d/e/a",
    "/media/n",
    "/media/n/a",
    "/backup/a",
    "/backup/d",
    "/backup/d/a",
    "/backup/d/e",
    "/backup/n",
];

fn world() -> World {
    let world = World::on(&TestCore::new(FixedAccessPolicy::allow()));
    world.put("/media/a", "1");
    world.put("/media/b", "2");
    world.put("/media/d/a", "3");
    world.put("/media/d/e/a", "4");
    world.put("/backup/a", "5");
    world.put("/backup/d/a", "6");
    world.put_folder("/media/d/empty");
    world.put_folder("/media/e");
    world
}

fn operation() -> impl Strategy<Value = Operation> {
    let place = || select(PLACES);
    prop_oneof![
        4 => (place(), place()).prop_map(|(from, to)| mv(from, to)),
        3 => (place(), select(&["a", "b", "d", "e", "n"][..]))
            .prop_map(|(path, name)| rename(path, name)),
        1 => place().prop_map(mkdir),
        1 => (place(), 0..1000).prop_map(|(path, number)| write(path, &format!("written {number}"))),
    ]
}

/// Whether the core would take such a plan is not asked: a worker must cope with each, and a job that fails is taken
/// back as far as it came.
fn operations() -> impl Strategy<Value = Vec<Operation>> {
    let makes_sense = |operation: &Operation| match operation {
        Operation::Move { from, to } => !from.contains(to) && !to.contains(from),
        Operation::Rename { path, new_name } => path.name() != Some(new_name),
        _ => true,
    };
    let operation = operation().prop_filter("a move into itself", makes_sense);
    proptest::collection::vec(operation, 1..6)
}

fn cut() -> impl Strategy<Value = Option<Cut>> {
    let cut = (1..14usize, any::<bool>()).prop_map(|(at, arrives)| Cut { at, arrives });
    prop_oneof![1 => Just(None), 2 => cut.prop_map(Some)]
}

/// The contents of all files that no plan wrote, one entry for each.
fn contents(tree: &Tree) -> Vec<&str> {
    let files = tree.values().filter_map(|item| item.strip_prefix("file "));
    let mut files: Vec<_> = files.filter(|text| !text.starts_with("written")).collect();
    files.sort_unstable();
    files
}

/// The files that no plan wrote.
fn not_written(tree: &Tree) -> Tree {
    let mut files = files(tree);
    files.retain(|_, item| !item.starts_with("file written"));
    files
}

/// The files that are also in their old place, with the same content. Each file of [`world`] has a content of its own.
fn doubles(now: &Tree, before: &Tree) -> Tree {
    let mut doubles = not_written(now);
    doubles.retain(|path, item| {
        let mut places = before.iter().filter(|(_, was)| *was == item);
        !before.contains_key(path) && places.any(|(place, _)| now.get(place) == Some(item))
    });
    doubles
}

/// Nothing is lost or changed, and nothing is there twice but the copy of a move to another disk that was cut off before it
/// removed the original: the undo cannot tell whose the copy is, so it says so and leaves it.
fn check_no_file_is_lost(
    operations: Vec<Operation>,
    policy: ConflictPolicy,
    [of_job, of_undo]: [Option<Cut>; 2],
) -> Result<(), TestCaseError> {
    let world = world();
    let before = world.tree();
    let id = world.job_with("j1", operations, policy, of_job);
    let preview = world.preview(&id);
    let mut is_whole = preview.left_out.is_empty();
    if preview.plan.is_some() {
        let (_, outcome) = world.undo(&preview, of_undo);
        is_whole &= outcome.result.items_skipped.is_none();
    }
    let mut now = world.tree();
    for path in doubles(&now, &before).into_keys() {
        let copy = test_path(&path);
        let mut left = preview.left_out.iter();
        let is_told = left.any(|left| left.path == copy && left.reason.as_str() == "uncertain");
        prop_assert!(is_told, "{} is not named: {:?}", path, preview.left_out);
        prop_assert!(world.has_cut_move_to(&id, &copy), "{}", path);
        now.remove(&path);
    }
    prop_assert_eq!(contents(&now), contents(&before));
    if is_whole {
        prop_assert_eq!(not_written(&now), files(&before));
    }
    Ok(())
}

/// The worker ended when the copy was in place and the original not removed yet, and the next one did not end that move.
#[test]
fn the_copy_of_a_cut_move_stays_and_is_named() {
    let operations = vec![
        write("/backup/d/e", "written"),
        mv("/backup/d/a", "/media/n"),
        mv("/media/b", "/media/d"),
        rename("/backup/d/e", "b"),
        mv("/media/d", "/media/n/a"),
    ];
    let cut = Some(Cut {
        at: 5,
        arrives: false,
    });
    check_no_file_is_lost(operations.clone(), ConflictPolicy::Skip, [cut, None]).unwrap();

    let world = world();
    let before = world.tree();
    let id = world.job_with("j1", operations, ConflictPolicy::Skip, cut);
    let preview = world.preview(&id);
    assert_eq!(stays(&preview), ["/media/n uncertain"]);
    world.undo(&preview, None);
    let copy = BTreeMap::from([("/media/n".to_owned(), "file 6".to_owned())]);
    assert_eq!(doubles(&world.tree(), &before), copy);
}

fn makes_folder(operations: &[Operation], folder: &VfsPath) -> bool {
    let mut operations = operations.iter();
    operations.any(|operation| matches!(operation, Operation::Mkdir { path } if path == folder))
}

fn writes(operations: &[Operation]) -> bool {
    let mut operations = operations.iter();
    operations.any(|operation| matches!(operation, Operation::WriteFile { .. }))
}

fn policy() -> impl Strategy<Value = ConflictPolicy> {
    select(&[ConflictPolicy::Skip, ConflictPolicy::Rename][..])
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_job_and_its_undo_give_back_the_tree(
        operations in operations(),
        policy in policy(),
        stopped in cut(),
    ) {
        let world = world();
        let before = world.tree();
        let id = world.job_with("j1", operations.clone(), policy, None);
        let after = world.tree();
        let preview = world.preview(&id);
        if !preview.left_out.is_empty() {
            // Of a written file that went to another disk only a copy comes back, which nothing proves to be it. It
            // stays, and then what it stands in the way of. And a job that emptied a folder and then failed to make it
            // looks like one that made it and was cut off.
            let left = &preview.left_out;
            let mut unsure = left.iter().filter(|left| left.reason.as_str() == "uncertain");
            let is_known = unsure.any(|left| writes(&operations) || makes_folder(&operations, &left.path));
            prop_assert!(is_known, "{:?}", left);
            if preview.plan.is_some() {
                world.undo(&preview, stopped);
            }
            let now = world.tree();
            prop_assert_eq!(contents(&now), contents(&before));
            return Ok(());
        }
        if preview.plan.is_none() {
            prop_assert_eq!(&after, &before);
            return Ok(());
        }
        let (undo, outcome) = world.undo(&preview, stopped);
        let now = world.tree();
        if stopped.is_some() && now != before && world.has_untold_folder(&undo) {
            // The worker ended right after it made a folder and nobody knows whose that is. It stays, and what goes through it.
            prop_assert!(outcome.result.warnings.is_some());
            prop_assert_eq!(contents(&now), contents(&before));
            return Ok(());
        }
        prop_assert_eq!(now, before, "{:?}", outcome);
        // And back again, but what an undo removed does not come back.
        let has_written = files(&after).values().any(|item| item.starts_with("file written"));
        if stopped.is_none() && !has_written {
            let again = world.preview(&undo);
            prop_assert_eq!(&again.left_out, &[]);
            world.undo(&again, None);
            prop_assert_eq!(world.tree(), after);
        }
    }

    #[test]
    fn no_file_is_lost_when_the_job_was_stopped_in_the_middle(
        operations in operations(),
        policy in policy(),
        cuts in [cut(), cut()],
    ) {
        check_no_file_is_lost(operations, policy, cuts)?;
    }

    #[test]
    fn the_users_work_stays_as_it_is(
        operations in operations(),
        policy in policy(),
        [of_job, of_undo] in [cut(), cut()],
        work in work(),
        late in work(),
    ) {
        let world = world();
        let id = world.job_with("j1", operations, policy, of_job);
        let theirs = do_work(&world, &work, "before");
        let preview = world.preview(&id);
        if preview.plan.is_none() {
            return Ok(());
        }
        // What they did before the preview may be undone by their own work after it.
        let newer = do_work(&world, &late, "after");
        let known = world.tree();
        let theirs = theirs.into_iter().chain(newer).filter(|(path, item)| known.get(path) == Some(item));
        let theirs: Vec<_> = theirs.collect();
        world.undo(&preview, of_undo);
        let now = world.tree();
        for (path, item) in theirs {
            prop_assert_eq!(now.get(&path), Some(&item), "{}", path);
        }
        prop_assert_eq!(contents(&now), contents(&known));
    }
    /// A job, its undo and the undo of that, each stopped anywhere, with steps left out and the user at work before each
    /// preview, after it and while the worker is down.
    #[test]
    fn an_undo_and_its_undo_leave_the_users_work_alone(
        operations in operations(),
        policy in policy(),
        [of_job, of_undo, of_redo] in [cut(), cut(), cut()],
        works in [[work(), work(), work()], [work(), work(), work()]],
        left_out in btree_set(0..8usize, 0..4),
    ) {
        let world = world();
        let mut id = world.job_with("j1", operations, policy, of_job);
        for (of_worker, [before, after, down]) in [of_undo, of_redo].into_iter().zip(works) {
            let mut theirs = do_work(&world, &before, &format!("{id} before"));
            let preview = world.preview(&id);
            let Some(stored) = &preview.plan else {
                return Ok(());
            };
            let count = stored.plan.operations.len();
            let mut excluded = left_out.clone();
            excluded.retain(|index| *index < count);
            if excluded.len() == count {
                excluded.clear();
            }
            theirs.extend(do_work(&world, &after, &format!("{id} after")));
            let mut known = world.tree();
            let was_down = Cell::new(false);
            let (undo, outcome) = world.undo_without(&preview, excluded, of_worker, || {
                theirs.extend(do_work(&world, &down, &format!("{id} down")));
                known = world.tree();
                was_down.set(true);
            });
            let now = world.tree();
            // Their own later work may have undone it, and a file that the undo had set aside gets its name back.
            theirs.retain(|path, item| known.get(path) == Some(item) && !path.contains(".fdash-"));
            for (path, item) in &theirs {
                prop_assert_eq!(now.get(path), Some(item), "{}: {:?}", path, outcome);
            }
            let (known, now) = (contents(&known), contents(&now));
            if was_down.get() {
                // A file that goes to another disk may be at both places then.
                prop_assert_eq!(BTreeSet::from_iter(known), BTreeSet::from_iter(now));
            } else {
                prop_assert_eq!(known, now);
            }
            id = undo;
        }
    }
}
