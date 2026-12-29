//! The stacks of undo and redo, which come from the steps alone.

use crate::segment::Segment;

/// How to take back one step: the `after` bytes at `at` become `before` again.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    pub(crate) group: u64,
    pub(crate) at: u64,
    pub(crate) before: Vec<Segment>,
    pub(crate) after: u64,
}

/// A group is what lies on top of a stack with one group number, the newest first.
#[derive(Debug, Clone, Default)]
pub(crate) struct History {
    pub(crate) undo: Vec<Change>,
    pub(crate) redo: Vec<Change>,
}

pub(crate) fn top_group(stack: &[Change]) -> impl Iterator<Item = &Change> {
    let group = stack.last().map(|change| change.group);
    let newest_first = stack.iter().rev();
    newest_first.take_while(move |change| Some(change.group) == group)
}
