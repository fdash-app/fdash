//! Folders that the plan of an undo makes and nothing in it needs.

use std::collections::{HashMap, HashSet};
use std::mem;

use fdash_domain::{DomainError, EntryKind, Operation, UndoGuard, VfsPath};

use super::names::Names;
use super::planner::{Planner, Thing, WayBack};

/// The folder that the undo makes by this operation, or removes again.
fn own_folder<'a>(operation: &'a Operation, guard: &UndoGuard) -> Option<&'a VfsPath> {
    match operation {
        Operation::Mkdir { path } => Some(path),
        Operation::Delete { path } if guard.mark.is_none() => Some(path),
        _ => None,
    }
}

impl WayBack {
    /// Folders that are made and removed with nothing in between are not made at all, and neither are `abandoned` ones (by
    /// [`Names::of_path`]).
    pub(super) fn drop_unused_folders(&mut self, names: &Names, abandoned: &HashSet<String>) {
        let folder_of = |(operation, guard): (&Operation, &UndoGuard)| {
            let folder = own_folder(operation, guard)?;
            Some(names.of_path(folder))
        };
        let steps = || self.operations.iter().zip(&self.guards);
        // How many times more often a folder is made than removed.
        let mut left_over = HashMap::<String, i64>::new();
        for step in steps() {
            if let Some(folder) = folder_of(step) {
                let is_made = matches!(step.0, Operation::Mkdir { .. });
                *left_over.entry(folder).or_default() += if is_made { 1 } else { -1 };
            }
        }
        let may_go = |step| {
            let folder = folder_of(step)?;
            let is_pair = left_over.get(&folder) == Some(&0);
            (is_pair || abandoned.contains(&folder)).then_some(folder)
        };
        let mut used = HashSet::new();
        for step in steps().filter(|step| may_go(*step).is_none()) {
            for path in step.0.sources().iter().chain(&*step.0.targets()) {
                let mut next = Some(path.clone());
                // Those above a known one are known too.
                while let Some(folder) = next.filter(|folder| used.insert(names.of_path(folder))) {
                    next = folder.parent();
                }
            }
        }
        let is_kept = |step| may_go(step).is_none_or(|folder| used.contains(&folder));
        let keeps: Vec<bool> = steps().map(is_kept).collect();
        self.keep(&keeps);
    }

    /// `keeps`: for each operation, whether it stays in the plan.
    fn keep(&mut self, keeps: &[bool]) {
        let lost_others: HashSet<_> = mem::take(&mut self.lost_others).into_iter().collect();
        let steps = mem::take(&mut self.operations).into_iter();
        let steps = steps.zip(mem::take(&mut self.guards)).zip(keeps);
        for (index, ((operation, guard), is_kept)) in steps.enumerate() {
            if *is_kept {
                if lost_others.contains(&index) {
                    self.lost_others.push(self.operations.len());
                }
                self.operations.push(operation);
                self.guards.push(guard);
            }
        }
    }
}

impl Planner<'_> {
    /// The job took the folder `to` to `from`, and the undo made it there again only to take it back. When `to` has all of its
    /// folders already and nothing else went to `from`, as after an undo that did this part before, `from` is not made. Answers
    /// whether that is so.
    pub(super) async fn abandon(
        &mut self,
        from: &VfsPath,
        to: &VfsPath,
    ) -> Result<bool, DomainError> {
        let Some(made) = self.view.fresh_folders(from) else {
            return Ok(false);
        };
        for folder in &made {
            let Some(rest) = from.relative_segments(folder) else {
                return Ok(false);
            };
            let is_there = match self.thing_at(&to.descendant(rest)).await? {
                Thing::Own => true,
                Thing::Item(entry) => entry.kind == EntryKind::Directory,
                Thing::Nothing | Thing::Unknown => false,
            };
            if !is_there {
                return Ok(false);
            }
        }
        self.view.remove(from);
        let made = made.iter().map(|folder| self.names.of_path(folder));
        self.abandoned.extend(made);
        Ok(true)
    }
}
