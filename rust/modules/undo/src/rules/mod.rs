//! What an undo is made of: the records of the job, a look at what is there now, and the plan.

mod left_out;
mod limits;
mod looker;
mod names;
mod own_changes;
mod planner;
mod records;
mod stays;
mod steps_back;
mod undo_job;
mod unused_folders;
mod view;
mod written_files;

#[cfg(test)]
pub(crate) use left_out::LeftList;
pub(crate) use left_out::LeftOut;
pub(crate) use limits::Limits;
pub(crate) use undo_job::{UndoJob, UndoPreview};
