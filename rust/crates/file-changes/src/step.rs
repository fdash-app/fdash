//! One step of the changes of a file, and why one is refused.

use std::fmt;

/// At one place some bytes went and others came.
#[derive(Clone, PartialEq, Eq)]
pub struct Step {
    /// One more than the number of the step before it.
    pub number: u64,
    /// The place in the text as it is before the step.
    pub at: u64,
    /// How many bytes went from there.
    pub went: u64,
    /// The bytes that came there.
    pub came: Vec<u8>,
    pub kind: StepKind,
    /// What is undone at once, such as a word or a paste: steps of one group that follow each other. An undo or a
    /// redo names the group it takes back or does again.
    pub group: u64,
}

/// Without the bytes: contents are never logged.
impl fmt::Debug for Step {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut fields = formatter.debug_struct("Step");
        fields.field("number", &self.number).field("at", &self.at);
        fields.field("went", &self.went);
        fields.field("came", &format_args!("{} bytes", self.came.len()));
        fields.field("kind", &self.kind).field("group", &self.group);
        fields.finish()
    }
}

impl Step {
    /// The length of a text of `length` bytes after the step, or why it cannot be made on it. With its number this is all
    /// that can be wrong with a step.
    pub fn length_after(&self, length: u64) -> Result<u64, StepError> {
        let (at, went) = (self.at, self.went);
        if at.checked_add(went).is_none_or(|end| end > length) {
            return Err(StepError::Outside { at, went, length });
        }
        let left = length - went;
        left.checked_add(self.came.len() as u64)
            .ok_or(StepError::TooLarge)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Typed,
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StepError {
    #[error("step {number} does not follow: the next one is {expected}")]
    OutOfOrder { number: u64, expected: u64 },
    #[error("{went} bytes at {at} are not in a text of {length} bytes")]
    Outside { at: u64, went: u64, length: u64 },
    #[error("there is no step {number}")]
    Unknown { number: u64 },
    #[error("a number or a length is too large")]
    TooLarge,
}
