//! What a user does at random around a job and its undo.

use std::collections::BTreeSet;

use fdash_application::testing::test_path;
use proptest::prelude::*;
use proptest::sample::select;

use super::round_trips::PLACES;
use super::tree::Tree;
use super::world::World;

pub(super) fn files(tree: &Tree) -> Tree {
    let mut files = tree.clone();
    files.retain(|_, item| item != "directory");
    files
}

/// What the user does after a job.
#[derive(Debug, Clone)]
pub(super) enum Work {
    Put(&'static str),
    Edit(usize),
    Remove(usize),
    /// Moves an item into the root.
    Take(usize),
    Folder(&'static str),
}

pub(super) fn work() -> impl Strategy<Value = Vec<Work>> {
    let place = || select(PLACES);
    let one = prop_oneof![
        place().prop_map(Work::Put),
        any::<usize>().prop_map(Work::Edit),
        any::<usize>().prop_map(Work::Remove),
        any::<usize>().prop_map(Work::Take),
        place().prop_map(Work::Folder),
    ];
    proptest::collection::vec(one, 1..4)
}

/// Does it where that is possible, and answers what the user made, by its place. `when` tells their files of one time from
/// those of another.
pub(super) fn do_work(world: &World, work: &[Work], when: &str) -> Tree {
    let mut theirs = BTreeSet::new();
    for (number, one) in work.iter().enumerate() {
        let tree = world.tree();
        let of_files = files(&tree);
        let files: Vec<&String> = of_files.keys().collect();
        let nth = |index: usize, of: &[&String]| {
            let index = index.checked_rem(of.len())?;
            of.get(index).map(|path| (*path).clone())
        };
        let text = format!("user {when} {number}");
        let is_free = |path: &str| {
            let mut above = test_path(path).parent();
            let mut is_free = !tree.contains_key(path);
            while let Some(folder) = above {
                let item = tree.get(&folder.to_string());
                is_free &= item.is_none_or(|item| item == "directory");
                above = folder.parent();
            }
            is_free
        };
        match one {
            Work::Put(path) if is_free(path) => {
                world.put(path, &text);
                theirs.insert((*path).to_owned());
            }
            Work::Folder(path) if is_free(path) => {
                world.put_folder(path);
                theirs.insert((*path).to_owned());
            }
            Work::Edit(index) => {
                if let Some(path) = nth(*index, &files) {
                    world.edit(&path, &text);
                    theirs.insert(path);
                }
            }
            Work::Remove(index) => {
                if let Some(path) = nth(*index, &files) {
                    world.remove(&path);
                    theirs.remove(&path);
                }
            }
            Work::Take(index) => {
                let all: Vec<&String> = tree.keys().collect();
                if let Some(path) = nth(*index, &all) {
                    let root = if path.starts_with("/media") {
                        "media"
                    } else {
                        "backup"
                    };
                    let to = format!("/{root}/taken {when} {number}");
                    if world.rename(&path, &to).is_ok() {
                        theirs.retain(|place| {
                            place != &path && !place.starts_with(&format!("{path}/"))
                        });
                        theirs.insert(to);
                    }
                }
            }
            Work::Put(_) | Work::Folder(_) => {}
        }
    }
    let mut tree = world.tree();
    tree.retain(|path, _| theirs.contains(path));
    tree
}
