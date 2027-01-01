//! Files of a screen that a test changes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use bytes::Bytes;
use fdash_domain::{DomainError, DomainErrorCode, Entry, EntryKind, VfsPath};
use futures_util::{StreamExt as _, stream};

use super::Recording;
use crate::ports::{ByteRange, ByteSource, byte_source};
use crate::screens::ScreenFiles;

/// Each file is its text and its time; one that is not there is `NOT_FOUND`.
#[derive(Debug, Default)]
pub struct FakeScreenFiles {
    files: Mutex<HashMap<VfsPath, (String, i64)>>,
    /// The files that were looked at, in order.
    pub looks: Recording<VfsPath>,
    /// Reads answer their bytes and then never end, as on a disk that hangs.
    pub hangs: AtomicBool,
}

impl FakeScreenFiles {
    pub fn put(&self, path: &VfsPath, text: &str, mtime_ms: i64) {
        self.files()
            .insert(path.clone(), (text.to_owned(), mtime_ms));
    }

    pub fn remove(&self, path: &VfsPath) {
        self.files().remove(path);
    }

    fn files(&self) -> std::sync::MutexGuard<'_, HashMap<VfsPath, (String, i64)>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file(&self, path: &VfsPath) -> Result<(String, i64), DomainError> {
        let missing = || DomainError::new(DomainErrorCode::NotFound, "Not there");
        self.files().get(path).cloned().ok_or_else(missing)
    }
}

#[async_trait]
impl ScreenFiles for FakeScreenFiles {
    async fn stat(&self, path: &VfsPath, _max_age_ms: i64) -> Result<Entry, DomainError> {
        self.looks.push(path.clone());
        let (text, mtime_ms) = self.file(path)?;
        Ok(Entry {
            path: path.clone(),
            kind: EntryKind::File,
            size: u64::try_from(text.len()).ok(),
            mtime_ms,
            mode: None,
            is_hidden: false,
            symlink: None,
            shortcut: None,
            child_count: None,
            identity: None,
            born: None,
            born_uncertain: false,
            links: None,
        })
    }

    async fn read(&self, path: &VfsPath, range: ByteRange) -> Result<ByteSource, DomainError> {
        let bytes = Bytes::from(self.file(path)?.0);
        let at =
            |offset: u64| usize::try_from(offset).map_or(bytes.len(), |at| at.min(bytes.len()));
        let start = at(range.start);
        let end = range.end.map_or(bytes.len(), at).max(start);
        let bytes = byte_source(bytes.slice(start..end));
        Ok(if self.hangs.load(Ordering::SeqCst) {
            bytes.chain(stream::pending()).boxed()
        } else {
            bytes
        })
    }
}
