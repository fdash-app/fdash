//! How much one undo may be.

#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// `MAX_UNDO_OPERATIONS` of the contract (`tests/limits.rs` keeps them equal).
    pub(crate) operations: usize,
    /// A job may have more steps than an undo has operations, because some of them never go back.
    pub(crate) records: usize,
    /// Items a preview looks at in the folders that go back whole. The worker looks at all of them, right before.
    pub(crate) walked: usize,
}

impl Limits {
    /// Items a preview names of those that stay; it counts them all. `MAX_LEFT_OUT` of the contract (`tests/limits.rs` keeps
    /// them equal).
    pub(crate) const LEFT_OUT: usize = 1000;
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            operations: 50_000,
            records: 150_000,
            walked: 10_000,
        }
    }
}
