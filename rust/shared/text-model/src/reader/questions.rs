//! The questions about the bytes of a file that are on their way, and answers that wait until it is known which file they
//! are of.

use super::ranges::RangeAnswer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    Part(u64),
    Refresh,
    /// Reads some of what is kept again, for the answers that wait.
    Look,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Asked {
    pub purpose: Purpose,
    pub from: u64,
    pub to: u64,
}

#[derive(Debug)]
pub(super) struct Answered {
    pub id: u64,
    pub asked: Asked,
    pub answer: RangeAnswer,
}

/// Bytes that are kept and read again.
#[derive(Debug)]
pub(super) struct Look {
    pub from: u64,
    pub bytes: Vec<u8>,
    /// How many of the answers that wait came before it was asked.
    pub covers: usize,
}
