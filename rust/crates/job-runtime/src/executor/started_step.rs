//! A step from its announcement to what is recorded of its end.

use fdash_domain::{Entry, StepEnding, StepRef, VfsPath};

/// A step that was announced.
#[derive(Debug, Clone)]
pub(super) struct StartedStep {
    pub(super) seq: u64,
    pub(super) operation_index: usize,
    pub(super) step_ref: StepRef,
    /// The temporary file of a step that writes; `None` also when its target is a root.
    pub(super) partial: Option<VfsPath>,
}

/// Why a step leaves its item as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SkipReason {
    /// The conflict policy or the user says so.
    Chosen,
    /// The job itself does not do it, so its source must stay.
    Kept,
}

/// What is recorded of an ended step: where it took its item, where it put it, and how.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct StepPaths<'p> {
    pub(super) source: Option<&'p VfsPath>,
    pub(super) target: Option<&'p VfsPath>,
    pub(super) ending: Option<StepEnding>,
    pub(super) made: Option<&'p Entry>,
    /// An earlier attempt did the step without telling, so nobody knows when.
    pub(super) was_done_before: bool,
}

impl<'p> StepPaths<'p> {
    pub(super) fn between(source: &'p VfsPath, target: &'p VfsPath) -> Self {
        Self {
            source: Some(source),
            target: Some(target),
            ..Self::default()
        }
    }

    pub(super) fn ending(self, ending: impl Into<Option<StepEnding>>) -> Self {
        let ending = ending.into();
        Self { ending, ..self }
    }

    pub(super) fn done_before(self) -> Self {
        Self {
            was_done_before: true,
            ..self
        }
    }

    /// `made` as it was found after the step, `None` when that cannot be told.
    pub(super) fn made(self, made: Option<&'p Entry>) -> Self {
        Self { made, ..self }
    }
}
