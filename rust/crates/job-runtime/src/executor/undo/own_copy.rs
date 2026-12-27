//! The copy of a step back whose source then stays.

use fdash_domain::{DomainError, Entry, ItemMark, is_same_item};

use super::Left;
use super::left::MAX_NAMED;
use crate::executor::execution_state::ExecutionState;
use crate::executor::step_window::{PreparedStep, StepAction};

impl ExecutionState<'_> {
    /// The copy an undo made just now, when it is certainly the one. That of an earlier attempt may have been in use since.
    pub(in crate::executor) fn own_copy(&self, step: &PreparedStep) -> Option<Entry> {
        self.input.plan.undo.as_ref()?;
        if matches!(step.action, StepAction::Finish { .. }) {
            return None;
        }
        let copy = self.stat(&step.target.to).ok()?;
        ItemMark::of(&step.source).looks_like(&copy).then_some(copy)
    }

    /// The source of a step changed or went while its copy was made. A copy of what it was before is of no use beside a
    /// source that stays; without the source it is all there is. One that stays is named.
    pub(in crate::executor) fn end_copy(
        &mut self,
        step: &PreparedStep,
        copy: Option<&Entry>,
        error: &DomainError,
    ) {
        let left = Left::of(error).filter(|_| self.input.plan.undo.is_some());
        let source_stays = match left {
            Some(Left::Changed) => true,
            Some(Left::Gone) => false,
            // The copy is the source itself, or the step failed as in any job.
            _ => return,
        };
        let path = &step.target.to;
        let Ok(now) = self.stat(path) else {
            return;
        };
        if source_stays
            && copy.is_some_and(|copy| {
                ItemMark::of(copy).is_marked_item(&now) && is_same_item(copy, &now)
            })
            && let Ok(provider) = self.provider(path)
            && provider.remove(path, false).is_ok()
        {
            return;
        }
        if self.left_by_undo < MAX_NAMED {
            self.warn("A copy from before the last change is here", path);
        }
    }
}
