//! One step of the changes of a file, and why one is refused.

/// At one place some bytes went and others came.
#[derive(Debug, Clone, PartialEq, Eq)]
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
