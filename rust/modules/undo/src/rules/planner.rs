//! Makes the plan that takes a job back: its operations from the last to the first, each only as far as what is there
//! now is certainly what the job left.

use std::collections::{HashMap, HashSet};

use fdash_application::ports::StepRecords;
use fdash_domain::{
    DomainError, Entry, EntryKind, ItemMark, JobId, Operation, Plan, Recognition, UndoGuard,
    VfsPath,
};

use super::left_out::{LeftList, LeftOut, Reason};
use super::looker::{Looker, Seen};
use super::names::Names;
use super::own_changes::FOLDER_TIME_STEP_MS;
use super::records::{OfOperation, Records};
use super::stays::Stays;
use super::view::{Place, View};

#[derive(Debug, Default)]
pub(super) struct WayBack {
    pub(super) operations: Vec<Operation>,
    /// One for each operation.
    pub(super) guards: Vec<UndoGuard>,
    /// Operations whose item replaced another one.
    pub(super) lost_others: Vec<usize>,
    pub(super) left: LeftList,
    /// `PlanUndo::own`.
    pub(super) own: Vec<ItemMark>,
    /// `UndoPreview::stopped_early`.
    pub(super) stopped_early: bool,
}

/// What an edit did to the marks of a file.
#[derive(Debug)]
pub(super) struct Edited {
    pub(super) before: ItemMark,
    pub(super) after: ItemMark,
}

/// What would have a name in the middle of the undo.
#[derive(Debug)]
pub(super) enum Thing {
    Nothing,
    /// A folder this undo makes.
    Own,
    /// With its path of today.
    Item(Box<Entry>),
    Unknown,
}

#[derive(Debug)]
pub(super) struct Planner<'a> {
    pub(super) looker: Looker<'a>,
    pub(super) view: View,
    pub(super) stays: Stays,
    pub(super) way: WayBack,
    /// Files, by their path of today, that go back as copies: new files for the steps before.
    pub(super) copied: HashSet<VfsPath>,
    /// Edited files by their path of today.
    pub(super) edited: HashMap<VfsPath, Edited>,
    /// When the job began, and whether it got to its end.
    pub(super) began: Began,
    pub(super) undone: &'a JobId,
    pub(super) names: Names,
    /// Folders not to make after all (`abandon`), by `Names::of_path`.
    pub(super) abandoned: HashSet<String>,
    /// The first operation that moved a folder in one go.
    first_folder: Option<usize>,
}

/// When a job began.
#[derive(Debug, Clone, Copy)]
pub(super) struct Began {
    pub(super) at: i64,
    /// It did not get to its end.
    pub(super) was_cut_off: bool,
}

pub(super) async fn plan_way_back(
    (id, undone): (&JobId, &Plan),
    began: Began,
    records: StepRecords,
    mut looker: Looker<'_>,
) -> Result<WayBack, DomainError> {
    let mut records = Records::new(records);
    let names = looker.open_roots(records.places()).await?;
    let places: HashSet<_> = records
        .places()
        .flat_map(|path| [Some(path.clone()), path.parent()])
        .flatten()
        .collect();
    looker.look_ahead(places).await?;
    let mut planner = Planner {
        looker,
        view: View::new(names.clone()),
        stays: Stays::new(names.clone()),
        way: WayBack::default(),
        copied: HashSet::new(),
        edited: HashMap::new(),
        began,
        undone: id,
        names,
        abandoned: HashSet::new(),
        first_folder: records.first_folder(),
    };
    for (index, operation) in undone.operations.iter().enumerate().rev() {
        let of = records.take(index);
        if planner.first_folder.is_some_and(|first| index > first) {
            planner.note_own(&of).await?;
        }
        planner.take_back(operation, of).await?;
    }
    let Planner {
        looker,
        mut way,
        names,
        abandoned,
        ..
    } = planner;
    way.drop_unused_folders(&names, &abandoned);
    way.stopped_early = looker.stopped_early();
    let since = way.guards.iter().filter_map(|guard| guard.until).min();
    way.own = since.map_or_else(Vec::new, |since| looker.own_since(since));
    Ok(way)
}

impl Planner<'_> {
    async fn take_back(
        &mut self,
        operation: &Operation,
        of: OfOperation,
    ) -> Result<(), DomainError> {
        match operation {
            Operation::Copy { to, .. } => {
                let copy = of
                    .done
                    .iter()
                    .find(|(step, _)| step.step_ref.is_whole_operation());
                let copy = copy.and_then(|(step, _)| step.target.as_ref());
                return self.stays_there(copy.unwrap_or(to), Reason::Copied).await;
            }
            Operation::Plugin(_) => {
                for output in &*operation.targets() {
                    self.stays_there(output, Reason::PluginFile).await?;
                }
                return Ok(());
            }
            Operation::EditFile(edit) => return self.stays_edited(&edit.path, &of).await,
            Operation::Delete { path } if of.has_done() && of.removed.is_empty() => {
                self.leave(self.stays.find(path), None, Reason::Deleted);
            }
            Operation::Mkdir { path }
                if of.made.is_empty() && (of.has_done() || self.began.was_cut_off) =>
            {
                self.name_untold_folder(path).await?;
            }
            Operation::Delete { .. }
            | Operation::Move { .. }
            | Operation::Rename { .. }
            | Operation::Mkdir { .. }
            | Operation::WriteFile { .. } => {}
        }
        for folder in &of.removed {
            let folder = self.stays.find(folder);
            if let Err(reason) = self.make_folder(&folder).await? {
                self.leave(folder, None, reason);
            }
        }
        for (step, intent) in of.done {
            self.step_back(operation, step, intent).await?;
        }
        for step in of.begun {
            self.begun_step_back(operation, step).await?;
        }
        for (folder, mark) in &of.made {
            self.remove_folder(folder, mark).await?;
        }
        Ok(())
    }

    pub(super) fn leave(&mut self, path: VfsPath, to: Option<VfsPath>, reason: Reason) {
        self.way.left.add(LeftOut { path, to, reason });
    }

    pub(super) fn add(&mut self, operation: Operation, guard: UndoGuard) {
        self.way.operations.push(operation);
        self.way.guards.push(guard);
    }

    /// Names what the operation left, when it is there.
    async fn stays_there(&mut self, path: &VfsPath, reason: Reason) -> Result<(), DomainError> {
        let path = self.stays.find(path);
        if !matches!(self.thing_at(&path).await?, Thing::Nothing) {
            self.leave(path, None, reason);
        }
        Ok(())
    }

    /// A worker that ended may have made a folder without telling; the next one found it there. Nothing is in it, or what
    /// is there would tell; one that is older was there before. The clock of a disk goes in steps, so what is made at a time
    /// can have an earlier one.
    async fn name_untold_folder(&mut self, path: &VfsPath) -> Result<(), DomainError> {
        let path = self.stays.find(path);
        if let Thing::Item(entry) = self.thing_at(&path).await?
            && entry.kind == EntryKind::Directory
            && entry.mtime_ms.saturating_add(FOLDER_TIME_STEP_MS) >= self.began.at
            && let Some(today) = self.looker.list(&entry.path).await?
            && self.view.is_empty(&path, &today)
        {
            self.leave(path, None, Reason::Uncertain);
        }
        Ok(())
    }

    /// An edit stays, and the steps before it know the file by what it is now.
    async fn stays_edited(&mut self, path: &VfsPath, of: &OfOperation) -> Result<(), DomainError> {
        let Some((_, intent)) = of.done.first() else {
            return Ok(());
        };
        let path = self.stays.find(path);
        if let (Thing::Item(entry), Some(intent)) = (self.thing_at(&path).await?, intent)
            && let Some(edit) = &intent.edit
        {
            let before = edit.old.clone();
            match self.edited.get_mut(&entry.path) {
                // Edited again later: what that edit found is what this one left.
                Some(later) if later.before == intent.source => later.before = before,
                Some(_) => {}
                None => {
                    let after = intent.source.clone();
                    self.edited.insert(entry.path, Edited { before, after });
                }
            }
        }
        self.leave(path, None, Reason::Edited);
        Ok(())
    }

    pub(super) async fn thing_at(&mut self, path: &VfsPath) -> Result<Thing, DomainError> {
        let today = match self.view.place(path) {
            Place::Nothing => return Ok(Thing::Nothing),
            Place::Own => return Ok(Thing::Own),
            Place::Today(today) => today,
        };
        Ok(match self.looker.look(&today).await? {
            Seen::Nothing => Thing::Nothing,
            Seen::Item(entry) => Thing::Item(entry),
            Seen::Unknown => Thing::Unknown,
        })
    }

    /// Makes `folder` and those above it that are missing, or says why that is not possible.
    pub(super) async fn make_folder(
        &mut self,
        folder: &VfsPath,
    ) -> Result<Result<(), Reason>, DomainError> {
        let mut missing = Vec::new();
        let mut next = folder.clone();
        loop {
            match self.thing_at(&next).await? {
                Thing::Own => break,
                Thing::Item(entry) if entry.kind == EntryKind::Directory => break,
                Thing::Item(_) => return Ok(Err(Reason::NameTaken)),
                Thing::Unknown => return Ok(Err(Reason::Uncertain)),
                Thing::Nothing => {
                    let Some(parent) = next.parent() else {
                        return Ok(Err(Reason::RootGone));
                    };
                    missing.push(next);
                    next = parent;
                }
            }
        }
        if let Some(locked) = self.looker.locked(folder).filter(|_| !missing.is_empty()) {
            return Ok(Err(locked));
        }
        for path in missing.into_iter().rev() {
            self.view.make(&path);
            self.add(Operation::Mkdir { path }, UndoGuard::default());
        }
        Ok(Ok(()))
    }

    /// Removes a folder that the job made, when it is that one and nothing is in it any more.
    async fn remove_folder(&mut self, made: &VfsPath, mark: &ItemMark) -> Result<(), DomainError> {
        let path = self.stays.find(made);
        let (today, mark) = match self.thing_at(&path).await? {
            Thing::Nothing => return Ok(()),
            Thing::Own => (Some(Vec::new()), None),
            Thing::Unknown => {
                self.leave(path, None, Reason::Uncertain);
                return Ok(());
            }
            Thing::Item(entry) => match mark.recognise_to_remove(&entry) {
                // Another folder has the name; the one of the job is gone.
                Recognition::Other => return Ok(()),
                Recognition::Likely => {
                    self.leave(path, None, Reason::Uncertain);
                    return Ok(());
                }
                Recognition::Certain => (self.looker.list(&entry.path).await?, Some(mark.clone())),
            },
        };
        let Some(today) = today else {
            self.leave(path, None, Reason::Uncertain);
            return Ok(());
        };
        if !self.view.is_empty(&path, &today) {
            // What stays in it says enough.
            if !self.way.left.has_in(&path) {
                self.leave(path, None, Reason::NotEmpty);
            }
            return Ok(());
        }
        if let Some(locked) = self.looker.locked(&path) {
            self.leave(path, None, locked);
            return Ok(());
        }
        self.view.remove(&path);
        let guard = UndoGuard {
            mark,
            ..UndoGuard::default()
        };
        self.add(Operation::Delete { path }, guard);
        Ok(())
    }
}
