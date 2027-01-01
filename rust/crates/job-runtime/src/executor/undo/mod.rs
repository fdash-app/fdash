//! Runs a plan that takes a finished job back (ADR-0055): each operation only where its guard still holds.

mod changed_folders;
mod guard;
mod left;
mod move_back;
mod own_copy;
mod remove;
mod set_aside;

use fdash_domain::{DomainError, EntryKind, Operation, PlanUndo, StepRef, UndoGuard};

use super::earlier_attempts::Ended;
use super::execution_state::ExecutionState;
use super::item_steps::invalid_target;
use super::plan_executor::check_free_space;
use super::scanner::PlanTotals;

pub(super) use changed_folders::ChangedFolders;
pub(super) use left::Left;

/// Every operation in order. One whose guard does not hold leaves its item as it is, says why and goes on. A resumed
/// undo does not look at what it did before, but knows the folders it changed.
pub(super) fn run_undo(state: &mut ExecutionState<'_>, undo: &PlanUndo) -> Result<(), DomainError> {
    let totals = scan(state, undo);
    check_free_space(state, &totals)?;
    state.progress.start_working(totals.items, totals.bytes);
    let ran = run_operations(state, undo);
    let ran = state.run_steps().and(ran);
    state.tell_left();
    ran
}

/// The marks tell the sizes, so nothing is looked up for the totals.
fn scan(state: &ExecutionState<'_>, undo: &PlanUndo) -> PlanTotals {
    let mut totals = PlanTotals::default();
    for (index, (operation, guard)) in guarded(state, undo).enumerate() {
        if state.ended_before(&StepRef::new(index, &[])).is_some() {
            continue;
        }
        totals.items += 1;
        if let Operation::Move { from, to } = operation
            && !guard.only_rename
            && let Some(mark) = &guard.mark
            && mark.kind != EntryKind::Directory
            && !state.input.roots.same_device(from, to)
        {
            let bytes = mark.size.unwrap_or(0);
            totals.bytes = totals.bytes.saturating_add(bytes);
            totals.add_incoming(state.input.roots, to, bytes);
        }
    }
    totals
}

fn guarded<'a>(
    state: &ExecutionState<'a>,
    undo: &'a PlanUndo,
) -> impl Iterator<Item = (&'a Operation, &'a UndoGuard)> {
    state.input.plan.operations.iter().zip(&undo.guards)
}

fn run_operations(state: &mut ExecutionState<'_>, undo: &PlanUndo) -> Result<(), DomainError> {
    let plan = state.input.plan;
    for (index, (operation, guard)) in plan.operations.iter().zip(&undo.guards).enumerate() {
        match state.ended_before(&StepRef::new(index, &[])) {
            Some(Ended::Done) => {
                state.remember_done(index, operation);
                continue;
            }
            Some(Ended::Skipped) => {
                state.items_skipped += 1;
                continue;
            }
            None => {}
        }
        state.check_cancelled()?;
        match operation {
            Operation::Move { from, to } => state.move_back(index, from, to, guard)?,
            Operation::Rename { path, new_name } => {
                let parent = path.parent().ok_or_else(|| invalid_target(path))?;
                state.move_back(index, path, &parent.child(new_name), guard)?;
            }
            Operation::Mkdir { path } => {
                state.run_steps()?;
                state.make_folder_again(index, path)?;
            }
            Operation::Delete { path } => {
                state.run_steps()?;
                state.remove_made(index, path, guard)?;
            }
            // Nothing else takes a job back; the plan would be a broken one.
            Operation::Copy { .. }
            | Operation::WriteFile { .. }
            | Operation::EditFile(_)
            | Operation::Plugin(_) => return Err(not_part_of_an_undo(operation)),
        }
    }
    Ok(())
}

fn not_part_of_an_undo(operation: &Operation) -> DomainError {
    let kind = operation.operation_type();
    let message = format!("An undo has no operation '{kind}'");
    let code = fdash_domain::DomainErrorCode::ValidationError;
    DomainError::new(code, message)
}

impl ExecutionState<'_> {
    /// What an operation that ended in an earlier attempt means for those after it.
    fn remember_done(&mut self, index: usize, operation: &Operation) {
        let targets = operation.targets();
        let sources = operation.sources().iter();
        let changed = sources.chain(&*targets).chain(operation.removes().iter());
        self.changed_before(&changed.collect::<Vec<_>>());
        match operation {
            Operation::Mkdir { path } => {
                if let Some(mark) = self.made_before(&StepRef::new(index, &[])) {
                    self.changed_folders.made(path, mark.clone());
                }
            }
            Operation::Delete { path } => self.changed_folders.removed(path),
            _ => {
                if let (Some(from), Some(to)) = (operation.sources().first(), targets.first()) {
                    self.changed_folders.moved(from, to);
                }
            }
        }
    }
}
