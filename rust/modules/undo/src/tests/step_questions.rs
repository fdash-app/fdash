//! What the records of a job say about its steps.

use fdash_application::ports::JobRepository as _;
use fdash_application::testing::run;
use fdash_domain::{JobId, Operation, VfsPath};

use super::world::World;

impl World {
    /// Whether a worker of the undo found a folder where one before it had begun to make one.
    pub(super) fn has_untold_folder(&self, undo: &JobId) -> bool {
        let plan = self.stored(undo).plan.unwrap();
        let records = run(self.jobs.step_records(undo, 1000)).unwrap().unwrap();
        let mut done = records.done.iter();
        done.any(|(step, _)| {
            let operation = plan.operations.get(step.operation_index);
            matches!(operation, Some(Operation::Mkdir { .. })) && step.made.is_none()
        })
    }

    /// Whether the job began to copy a file to `path` from another disk, for a move, and did not get to its end.
    pub(super) fn has_cut_move_to(&self, id: &JobId, path: &VfsPath) -> bool {
        let plan = self.stored(id).plan.unwrap();
        let records = run(self.jobs.step_records(id, 1000)).unwrap().unwrap();
        let mut begun = records.begun.iter();
        begun.any(|step| {
            let operation = plan.operations.get(step.operation_index);
            matches!(operation, Some(Operation::Move { .. }))
                && step.target == *path
                && step.source.root_id() != path.root_id()
        })
    }
}
