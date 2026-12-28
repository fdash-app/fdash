//! The files that an open screen of a plugin reads and watches.

use std::fmt;

use async_trait::async_trait;
use fdash_domain::{DomainError, Entry, VfsPath};

use crate::ports::{ByteRange, ByteSource};

/// Most files that one screen watches for changes (`SCREEN_LIMITS.watchedFiles` of the contracts;
/// `screen-limits.test.ts` compares them).
pub const MAX_WATCHED_FILES: usize = 32;

/// The files a screen may read, for its plugin and the user who opened it. Every use asks anew whether that is allowed.
#[async_trait]
pub trait ScreenFiles: fmt::Debug + Send + Sync {
    /// The file at `path`, for a link the one it leads to. An answer that another screen got less than `max_age_ms`
    /// ago will do.
    async fn stat(&self, path: &VfsPath, max_age_ms: i64) -> Result<Entry, DomainError>;

    /// Its bytes in the range; fewer at the end of the file.
    async fn read(&self, path: &VfsPath, range: ByteRange) -> Result<ByteSource, DomainError>;
}
