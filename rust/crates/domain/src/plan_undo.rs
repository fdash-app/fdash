//! What makes a plan an undo of a finished job (ADR-0055): a guard for each of its operations.

use std::collections::BTreeSet;

use crate::entry::{Entry, EntryKind};
use crate::entry_name::EntryName;
use crate::errors::{DomainError, DomainErrorCode};
use crate::file_edit::Sha256Sum;
use crate::ids::JobId;
use crate::job::{Job, JobKind, JobStatus};
use crate::operation::Operation;
use crate::own_temporary::UNDO_PREFIX;
use crate::plan::Plan;
use crate::step_intent::ItemMark;

/// What an operation of an undo has to find, asked right before it changes anything. Where it does not hold, the item
/// is left as it is and the job goes on.
///
/// | Operation         | Holds when                                                                        |
/// | ----------------- | --------------------------------------------------------------------------------- |
/// | `Rename`, `Move`  | the item is the marked one, nothing has its old name, nothing in a folder is new  |
/// | `Delete`          | the item is certainly the marked one: a file with the `content`, a folder empty   |
/// | `Mkdir`           | nothing has the name                                                              |
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoGuard {
    /// The item the job left there. `None`: a folder that this undo itself makes, and nothing for a `Mkdir`.
    pub mark: Option<ItemMark>,
    /// The item came by a rename, so it goes back only by one: another disk may be at the old place now.
    pub only_rename: bool,
    /// Of the bytes the job wrote into a file that goes: a program may save other ones and keep size and time. A file
    /// without it is not removed.
    pub content: Option<Sha256Sum>,
    /// Of a folder that goes back: when the job had put it there. Whatever in it changed later is somebody else's work, or
    /// one of [`PlanUndo::own`].
    pub until: Option<i64>,
}

/// The finished job that a plan takes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanUndo {
    pub job_id: JobId,
    /// Something that may still go back is not in the plan: the preview left it out, or the user did.
    pub is_partial: bool,
    /// One for each operation of the plan.
    pub guards: Vec<UndoGuard>,
    /// What the job itself changed in a folder after it had moved that, as the preview found it, ordered by time.
    pub own: Vec<ItemMark>,
}

impl PlanUndo {
    /// Without the guards of the operations at the given indexes.
    pub(crate) fn without(&self, excluded: &BTreeSet<usize>) -> Self {
        let guards = self.guards.iter().enumerate();
        Self {
            job_id: self.job_id.clone(),
            is_partial: self.is_partial || !excluded.is_empty(),
            guards: guards
                .filter(|(index, _)| !excluded.contains(index))
                .map(|(_, guard)| guard.clone())
                .collect(),
            own: self.own.clone(),
        }
    }

    /// Whether somebody else changed the item after `until` (`UndoGuard::until`). `item` is how it was before this undo
    /// did anything to it.
    pub fn is_newer(&self, item: &ItemMark, until: Option<i64>) -> bool {
        if until.is_some_and(|until| item.mtime_ms <= until) {
            return false;
        }
        let from = self.own.partition_point(|own| own.mtime_ms < item.mtime_ms);
        let same_time = self.own.iter().skip(from);
        let mut same_time = same_time.take_while(|own| own.mtime_ms == item.mtime_ms);
        !same_time.any(|own| own.is_same_as(item))
    }
}

/// How sure it is that an item is a marked one and unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recognition {
    /// Its creation time is that of the marked item, or its file number where no creation time tells.
    Certain,
    /// Kind, size and time are equal, and nothing says that it is another item. Enough to take it back, because
    /// nothing is lost by that; never to remove it, nor for a folder, which tells less of itself.
    Likely,
    /// Changed, or another item.
    Other,
}

impl Operation {
    /// Whether an undo can take it back, wholly or partly (ADR-0055). Copies, edits, deletes and what a plugin wrote
    /// stay as they are.
    fn can_go_back(&self) -> bool {
        matches!(
            self,
            Self::Move { .. } | Self::Rename { .. } | Self::Mkdir { .. } | Self::WriteFile { .. }
        )
    }
}

/// The name that the undo `job` gives the file of its operation `index` before it removes it. It is no temporary file of a job,
/// because nothing else may remove it: it can hold what the user saved.
pub fn aside_name(job: &JobId, index: usize) -> String {
    format!("{UNDO_PREFIX}{job}-{index}")
}

/// The undo and its operation that gave a file this name.
pub fn aside_of(name: &EntryName) -> Option<(JobId, usize)> {
    let (job, index) = name.as_str()?.strip_prefix(UNDO_PREFIX)?.rsplit_once('-')?;
    Some((JobId::parse(job).ok()?, index.parse().ok()?))
}

/// The reason of a job that ran before fdash kept records for an undo.
const NO_RECORDS: &str = "noRecords";

fn has_reason(refused: &DomainError, reason: &str) -> bool {
    let details = refused.details.as_ref();
    let found = details.and_then(|details| details.get("reason"));
    found == Some(&reason.into())
}

impl Job {
    /// Whether this is an undo that was asked to take back only a part of its job.
    pub fn undoes_partly(&self) -> bool {
        let undo = self.plan.as_ref().and_then(|plan| plan.undo.as_ref());
        undo.is_some_and(|undo| undo.is_partial)
    }

    /// Whether an undo may find something to take back; `None` when it left nothing that could go back, or did not end
    /// yet. What there is, only a look at its records and at the files tells.
    pub fn undoable(&self) -> Option<bool> {
        match self.undoable_plan() {
            Ok(_) => Some(true),
            Err(refused) if has_reason(&refused, NO_RECORDS) => Some(false),
            Err(_) => None,
        }
    }

    /// The plan of a job that can be undone now.
    pub fn undoable_plan(&self) -> Result<&Plan, DomainError> {
        let refused = |code, message: String, reason: &str| {
            let details = [
                ("jobId", self.id.as_str().into()),
                ("reason", reason.into()),
            ];
            Err(DomainError::new(code, message).with_details(details))
        };
        let has_ended = matches!(
            self.status,
            JobStatus::Succeeded | JobStatus::Failed | JobStatus::Cancelled
        );
        if !has_ended {
            let message = format!(
                "Only a job that ended can be undone, not '{}'; resume or cancel it first",
                self.status
            );
            return refused(DomainErrorCode::InvalidTransition, message, "notEnded");
        }
        if self.retried_as.is_some() {
            let message = "This job was retried; undo its retry, which holds the steps of both";
            return refused(DomainErrorCode::Conflict, message.to_owned(), "retried");
        }
        let plan = self.plan.as_deref();
        let Some(plan) = plan.filter(|_| self.kind == JobKind::Plan) else {
            let message = "This job left nothing that can be undone".to_owned();
            return refused(DomainErrorCode::Unsupported, message, "nothingToUndo");
        };
        // A folder that an undo removed can be made again.
        let is_undo = plan.undo.is_some();
        let removes = |operation: &Operation| matches!(operation, Operation::Delete { .. });
        let mut operations = plan.operations.iter();
        if !operations.any(|operation| operation.can_go_back() || is_undo && removes(operation)) {
            let message = "This job left nothing that can be undone".to_owned();
            return refused(DomainErrorCode::Unsupported, message, "nothingToUndo");
        }
        if !self.keeps_marks {
            let message =
                "This job ran before fdash kept what an undo needs, so it cannot be undone";
            return refused(DomainErrorCode::Unsupported, message.to_owned(), NO_RECORDS);
        }
        Ok(plan)
    }
}

impl ItemMark {
    /// Whether both are of one item in one state, as far as they tell.
    fn is_same_as(&self, other: &Self) -> bool {
        let of = |mark: &Self| {
            let place = mark.born.as_ref().or(mark.identity.as_ref()).cloned();
            (mark.kind, mark.size, mark.mtime_ms, place)
        };
        of(self) == of(other)
    }

    /// Whether `entry` is the marked item, unchanged. A folder is compared without its time, which changes with what is
    /// in it.
    pub fn recognise(&self, entry: &Entry) -> Recognition {
        let is_same = if self.kind == EntryKind::Directory {
            entry.kind == EntryKind::Directory
        } else {
            self.is_unchanged(entry)
        };
        if !is_same || self.has_other_birth(entry) {
            Recognition::Other
        } else if self.has_same_birth(entry) || self.has_identity_of(entry) {
            Recognition::Certain
        } else {
            Recognition::Likely
        }
    }

    /// [`Self::recognise`] for an item that is about to be removed: certain only by its number and its creation time. Neither
    /// is enough alone. Windows gives a new item the creation time of the one that had its name up to 15 seconds before, and
    /// ext4 gives a new folder the number of the one that was just removed.
    pub fn recognise_to_remove(&self, entry: &Entry) -> Recognition {
        match self.recognise(entry) {
            Recognition::Certain if !self.is_marked_item(entry) => Recognition::Likely,
            recognised => recognised,
        }
    }

    /// Whether `entry` is certainly the marked item, unchanged, under another name that nobody else gives: a rename changes the
    /// number on FAT, and keeps the creation time everywhere.
    pub fn is_same_renamed(&self, entry: &Entry) -> bool {
        self.recognise(entry) == Recognition::Certain && self.has_same_birth(entry)
    }
}
