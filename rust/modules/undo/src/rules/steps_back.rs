//! The way back of single items that a step moved or renamed.

use fdash_domain::{
    DomainError, Entry, EntryKind, IntendedStep, ItemMark, JobStep, Operation, Recognition,
    StepEnding, StepIntent, UndoGuard, VfsPath,
};
use sha2::{Digest as _, Sha256};

use super::left_out::Reason;
use super::planner::{Planner, Thing};
use super::written_files::Written;

/// How a step took its item to its place.
#[derive(Debug, Clone, PartialEq, Eq)]
enum How {
    /// By one rename, or nothing says otherwise.
    Renamed,
    /// By a copy, whose mark is known unless the job was stopped right after it.
    Copied(Option<ItemMark>),
}

/// A step that took an item from `expected` to `recorded`.
#[derive(Debug)]
struct Moved {
    recorded: VfsPath,
    expected: VfsPath,
    mark: ItemMark,
    how: How,
    /// It took the place of another one.
    replaced: bool,
    /// When it was there, or a time before that.
    until: i64,
}

/// The mark of a file that is a new one by the time it is asked for.
fn as_copy(entry: &Entry) -> ItemMark {
    ItemMark {
        identity: None,
        born: None,
        born_uncertain: false,
        ..ItemMark::of(entry)
    }
}

impl Planner<'_> {
    pub(super) async fn step_back(
        &mut self,
        operation: &Operation,
        step: JobStep,
        intent: Option<StepIntent>,
    ) -> Result<(), DomainError> {
        let Some(target) = step.target else {
            return Ok(());
        };
        match operation {
            Operation::WriteFile { content, .. } => {
                let written = Written {
                    recorded: target,
                    made: step.made,
                    content: Sha256::digest(content.as_bytes()).into(),
                    replaced: intent.is_some_and(|intent| intent.replaced),
                };
                self.remove_written(written).await
            }
            // The items of a folder that went one by one have steps of their own.
            Operation::Move { .. } | Operation::Rename { .. }
                if step.ending != Some(StepEnding::Walked) =>
            {
                let Some((expected, intent)) = step.source.zip(intent) else {
                    let path = self.stays.find(&target);
                    self.leave(path, None, Reason::Uncertain);
                    return Ok(());
                };
                let how = match step.ending {
                    Some(StepEnding::Copied) => How::Copied(step.made),
                    _ => How::Renamed,
                };
                let moved = Moved {
                    recorded: target,
                    expected,
                    mark: intent.source,
                    how,
                    replaced: intent.replaced,
                    until: step.ended_at.unwrap_or(self.began.at),
                };
                self.move_back(moved).await
            }
            _ => Ok(()),
        }
    }

    /// A step whose end nobody recorded: it goes back when it certainly happened, and is only named when it may have.
    pub(super) async fn begun_step_back(
        &mut self,
        operation: &Operation,
        step: IntendedStep,
    ) -> Result<(), DomainError> {
        if matches!(operation, Operation::Delete { .. }) {
            return self.give_name_back(step).await;
        }
        let is_move = matches!(operation, Operation::Move { .. } | Operation::Rename { .. });
        if !is_move && !matches!(operation, Operation::WriteFile { .. }) {
            return Ok(());
        }
        let IntendedStep {
            source,
            target,
            intent,
            ..
        } = step;
        let path = self.stays.find(&target);
        let found = match self.thing_at(&path).await? {
            Thing::Nothing | Thing::Own => return Ok(()),
            Thing::Unknown => {
                self.leave(path, None, Reason::Uncertain);
                return Ok(());
            }
            Thing::Item(entry) => entry,
        };
        let expected = self.stays.find(&source);
        let left = match self.thing_at(&expected).await? {
            Thing::Item(left) if is_move => Some(left),
            _ => None,
        };
        // What was in a folder that went one by one has steps of its own.
        if !intent.has_landed(Some(&found), left.as_deref())
            || found.kind == EntryKind::Directory && !intent.was_renamed(&found, left.as_deref())
        {
            return Ok(());
        }
        if !is_move || left.is_some() {
            self.leave(path, None, Reason::Uncertain);
            return Ok(());
        }
        let how = if intent.was_renamed(&found, None) {
            How::Renamed
        } else {
            How::Copied(None)
        };
        let moved = Moved {
            recorded: target,
            expected: source,
            mark: intent.source,
            how,
            replaced: intent.replaced,
            until: self.began.at,
        };
        self.move_back(moved).await
    }

    /// An undo that is taken back ended while a file it was removing had its other name (`aside_name`). Whatever the file holds
    /// by now, it may be what the user saved.
    async fn give_name_back(&mut self, step: IntendedStep) -> Result<(), DomainError> {
        if step.target == step.source {
            return Ok(());
        }
        let path = self.stays.find(&step.target);
        match self.thing_at(&path).await? {
            Thing::Item(entry) if entry.kind != EntryKind::Directory => {
                let moved = Moved {
                    recorded: step.target,
                    expected: step.source,
                    mark: ItemMark::of(&entry),
                    how: How::Renamed,
                    replaced: false,
                    until: self.began.at,
                };
                self.move_back(moved).await
            }
            Thing::Unknown => {
                self.leave(path, Some(step.source), Reason::Uncertain);
                Ok(())
            }
            Thing::Item(_) | Thing::Own | Thing::Nothing => Ok(()),
        }
    }

    async fn move_back(&mut self, moved: Moved) -> Result<(), DomainError> {
        let from = self.stays.find(&moved.recorded);
        let to = self.stays.find(&moved.expected);
        if from == to {
            // What the job did later, and what stays, put it there.
            let recorded = [&moved.recorded, &moved.expected];
            self.stays.went_back(recorded, [&from, &to], true);
            return Ok(());
        }
        let checked = match self.check_move(&moved, &from, &to).await? {
            Ok(guard) => match to.parent() {
                Some(parent) => self.make_folder(&parent).await?.map(|()| guard),
                None => Err(Reason::Uncertain),
            },
            Err(reason) => Err(reason),
        };
        let Checked { mark, today } = match checked {
            Ok(checked) => checked,
            Err(reason) => {
                let (recorded, expected) = (&moved.recorded, &moved.expected);
                if reason == Reason::NameTaken
                    && matches!(self.thing_at(&from).await?, Thing::Own)
                    && self.abandon(&from, &to).await?
                {
                    self.stays
                        .went_back([recorded, expected], [&from, &to], true);
                    return Ok(());
                }
                self.leave(from.clone(), Some(to), reason);
                self.stays.stays(recorded, expected, from);
                return Ok(());
            }
        };
        self.view.carry(&from, &to);
        let is_folder = moved.mark.kind == EntryKind::Directory;
        let recorded = [&moved.recorded, &moved.expected];
        self.stays.went_back(recorded, [&from, &to], is_folder);
        if moved.replaced {
            self.way.lost_others.push(self.way.operations.len());
        }
        let only_rename = moved.how == How::Renamed;
        if !only_rename {
            self.copied.extend(today);
        }
        let name = to.name().filter(|_| from.parent() == to.parent());
        let back = match name.cloned() {
            Some(new_name) if only_rename => Operation::Rename {
                path: from,
                new_name,
            },
            _ => Operation::Move { from, to },
        };
        let guard = UndoGuard {
            mark,
            only_rename,
            until: is_folder.then_some(moved.until),
            ..UndoGuard::default()
        };
        self.add(back, guard);
        Ok(())
    }

    async fn check_move(
        &mut self,
        moved: &Moved,
        from: &VfsPath,
        to: &VfsPath,
    ) -> Result<Result<Checked, Reason>, DomainError> {
        let checked = match self.thing_at(from).await? {
            Thing::Nothing => return Ok(Err(Reason::Gone)),
            Thing::Unknown => return Ok(Err(Reason::Uncertain)),
            Thing::Own if moved.mark.kind != EntryKind::Directory => {
                return Ok(Err(Reason::Changed));
            }
            Thing::Own => Checked {
                mark: None,
                today: None,
            },
            Thing::Item(entry) => {
                let Some(mark) = self.expected_mark(moved, &entry) else {
                    // A folder is told by what it is, never by what is in it: this is another one.
                    return Ok(Err(if entry.kind == EntryKind::Directory {
                        Reason::Uncertain
                    } else {
                        Reason::Changed
                    }));
                };
                if entry.kind == EntryKind::Directory {
                    // `expected_mark` answers only the mark of a folder that is certainly the one or likely it.
                    if mark.recognise(&entry) != Recognition::Certain {
                        return Ok(Err(Reason::Uncertain));
                    }
                    if let Some(reason) = self.looker.newer_in(&entry, moved.until).await? {
                        return Ok(Err(reason));
                    }
                }
                Checked {
                    mark: Some(mark),
                    today: Some(entry.path),
                }
            }
        };
        if let Some(locked) = self.looker.locked(from).or_else(|| self.looker.locked(to)) {
            return Ok(Err(locked));
        }
        if from.contains(to) {
            return Ok(Err(Reason::Uncertain));
        }
        Ok(match self.thing_at(to).await? {
            Thing::Nothing => Ok(checked),
            Thing::Unknown => Err(Reason::Uncertain),
            Thing::Own | Thing::Item(_) if self.view.is_one_name(from, to) => Ok(checked),
            Thing::Own | Thing::Item(_) => Err(Reason::NameTaken),
        })
    }

    /// The mark by which the worker will know the item, when what is there now is that item and unchanged.
    fn expected_mark(&self, moved: &Moved, entry: &Entry) -> Option<ItemMark> {
        let of_copy = || {
            let looks = moved.mark.looks_like(entry);
            looks.then(|| as_copy(entry))
        };
        if self.copied.contains(&entry.path) {
            return of_copy();
        }
        let mark = match &moved.how {
            How::Copied(None) => return of_copy(),
            How::Copied(Some(made)) => made,
            How::Renamed => &moved.mark,
        };
        let edited = self.edited.get(&entry.path);
        let edited = edited.filter(|edited| edited.before == *mark);
        let mark = edited.map_or(mark, |edited| &edited.after);
        (mark.recognise(entry) != Recognition::Other).then(|| mark.clone())
    }
}

/// An item that may go back.
#[derive(Debug)]
struct Checked {
    /// `None` for a folder this undo makes.
    mark: Option<ItemMark>,
    /// Where it is today.
    today: Option<VfsPath>,
}
