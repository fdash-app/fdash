//! Why an undo leaves an item as it is.

use fdash_domain::{DomainError, DomainErrorCode, VfsPath};
use fdash_json::Json;

use crate::executor::execution_state::ExecutionState;
use crate::executor::started_step::{SkipReason, StartedStep, StepPaths};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::executor) enum Left {
    Gone,
    Changed,
    NewInFolder,
    NameTaken,
    Uncertain,
    /// A folder that this undo made on the way, or somebody else since, with what went back into it.
    OnTheWay,
    NotEmpty,
    /// Its bytes cannot be compared with what the job wrote.
    Unreadable,
    /// Somebody else has an item of the name that a file gets before it is removed.
    AsideTaken,
    /// It changed in the moment it was about to be removed, or cannot be read any more, and its own name is taken.
    KeptAside,
    /// It came by a rename, and no rename leads back now.
    NoWayBack,
}

impl Left {
    fn message(self) -> &'static str {
        match self {
            Self::Gone => "Not taken back, because it or its old folder is not there any more",
            Self::Changed => "Left as it is, because it changed after the job",
            Self::NewInFolder => "Left as it is, because something in it changed after the job",
            Self::NameTaken => "Left where it is, because another item has its old name",
            Self::Uncertain => {
                "Left as it is, because nothing proves that it is what the job left there"
            }
            Self::OnTheWay => {
                "Left on its way back, because nothing proves that this folder is still the undo's own. Move by hand what is in it"
            }
            Self::NotEmpty => "Left as it is, because it is not empty",
            Self::Unreadable => {
                "Left as it is, because it cannot be read, so nothing proves that it is what the job wrote"
            }
            Self::AsideTaken => {
                "Left as it is, because another item has the name that fdash gives a file before it removes it"
            }
            Self::KeptAside => {
                "Kept under this name, because it is not certainly what the job wrote any more and another item has its own name"
            }
            Self::NoWayBack => {
                "Left where it is, because its old place is on another disk now or does not take it"
            }
        }
    }

    /// What a failed change of an undo's step tells about its item: things changed between the look and the step.
    /// `None` when the step really failed.
    pub(in crate::executor) fn of(error: &DomainError) -> Option<Self> {
        let details = error.details.as_ref();
        let reason = details.and_then(|details| details.get("reason"));
        let reason = reason.and_then(Json::as_text);
        let reason = reason.map(|reason| reason.to_string_lossy());
        match error.code {
            DomainErrorCode::NotFound => Some(Self::Gone),
            DomainErrorCode::AlreadyExists | DomainErrorCode::NotADirectory => {
                Some(Self::NameTaken)
            }
            DomainErrorCode::Unsupported => Some(Self::NoWayBack),
            DomainErrorCode::Cycle => Some(Self::Uncertain),
            DomainErrorCode::IoError => match reason.as_deref() {
                Some("sourceChanged") => Some(Self::Changed),
                Some("notEmpty") => Some(Self::NotEmpty),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Items named one by one in the result; more are counted.
pub(super) const MAX_NAMED: u64 = 100;

impl ExecutionState<'_> {
    /// Ends a step without its item. The job goes on.
    pub(in crate::executor) fn leave(
        &mut self,
        started: &StartedStep,
        paths: StepPaths<'_>,
        why: Left,
    ) {
        self.skip_step(started, paths, SkipReason::Kept);
        self.progress.add_items(1);
        self.left_by_undo += 1;
        if self.left_by_undo <= MAX_NAMED
            && let Some(path) = paths.source.or(paths.target)
        {
            self.warn(why.message(), path);
        }
    }

    pub(super) fn tell_left(&mut self) {
        let more = self.left_by_undo.saturating_sub(MAX_NAMED);
        if more > 0 {
            let message = format!("{more} more items were left as they are");
            self.warnings.push(message.into());
        }
    }

    /// `path` as it was left by a step that begins and ends with this.
    pub(super) fn leave_at(&mut self, index: usize, paths: StepPaths<'_>, why: Left) {
        let step_ref = fdash_domain::StepRef::new(index, &[]);
        let current: Option<&VfsPath> = paths.source.or(paths.target);
        let started = self.start_step(index, &step_ref, current, None);
        self.leave(&started, paths, why);
    }
}
