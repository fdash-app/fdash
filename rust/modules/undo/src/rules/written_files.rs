//! The way back of a file that the job wrote from its plan: it is removed.

use fdash_domain::{
    DomainError, Entry, ItemMark, Operation, Recognition, Sha256Sum, UndoGuard, VfsPath,
};

use super::left_out::Reason;
use super::planner::{Planner, Thing};

/// A file that a step wrote from its plan.
#[derive(Debug)]
pub(super) struct Written {
    pub(super) recorded: VfsPath,
    pub(super) made: Option<ItemMark>,
    pub(super) content: Sha256Sum,
    pub(super) replaced: bool,
}

impl Planner<'_> {
    /// Removes a file that the job wrote from its plan, when it is certainly that one and unchanged.
    /// The worker compares its bytes too, right before.
    pub(super) async fn remove_written(&mut self, written: Written) -> Result<(), DomainError> {
        let path = self.stays.find(&written.recorded);
        let checked = match self.thing_at(&path).await? {
            Thing::Nothing => {
                // An undo that ended in the middle left it under another name.
                if let Some(aside) = self.looker.set_aside(self.undone, &path).await? {
                    self.leave(aside, Some(path), Reason::Uncertain);
                    return Ok(());
                }
                Err(Reason::Gone)
            }
            Thing::Own => Err(Reason::Changed),
            Thing::Unknown => Err(Reason::Uncertain),
            Thing::Item(_) if written.replaced => Err(Reason::ReplacedFile),
            // A file that an undo copied back is another one than the job wrote.
            Thing::Item(entry) if self.copied.contains(&entry.path) => Err(Reason::Uncertain),
            Thing::Item(entry) => written_mark(written.made, &entry),
        };
        let locked = self.looker.locked(&path);
        match checked.and_then(|mark| locked.map_or(Ok(mark), Err)) {
            Ok(mark) => {
                self.view.remove(&path);
                let guard = UndoGuard {
                    mark: Some(mark),
                    content: Some(written.content),
                    ..UndoGuard::default()
                };
                self.add(Operation::Delete { path }, guard);
            }
            Err(reason) => self.leave(path, None, reason),
        }
        Ok(())
    }
}

/// The mark of a written file, when `entry` is certainly that one.
fn written_mark(made: Option<ItemMark>, entry: &Entry) -> Result<ItemMark, Reason> {
    let made = made.ok_or(Reason::Uncertain)?;
    match made.recognise_to_remove(entry) {
        Recognition::Other => Err(Reason::Changed),
        Recognition::Likely => Err(Reason::Uncertain),
        Recognition::Certain => Ok(made),
    }
}
