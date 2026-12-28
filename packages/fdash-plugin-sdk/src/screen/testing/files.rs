//! The files of a screen under test, in memory. They answer as the core does: a question tells what differs from what was told last.
use std::collections::BTreeMap;
use std::task::Waker;

use crate::bindings::host::fdash::plugin::files::FileChange;
use crate::failure;
use crate::screen::file::FilePath;
use crate::types::{Entry, EntryKind, ErrorCode, PathSegment, PluginError, VfsPath};

#[derive(Default)]
struct Written {
    /// Nothing while the file is not there.
    bytes: Option<Vec<u8>>,
    /// Each write is a millisecond later.
    at: i64,
}

#[derive(Default)]
pub(crate) struct TestFiles {
    files: BTreeMap<String, Written>,
    /// Size and time as they were told last; nothing of one that is missing.
    pub told: BTreeMap<String, Option<(u64, i64)>>,
    /// The number of the last question. A new one ends the one before.
    question: u64,
    waiting: Vec<Waker>,
}

impl TestFiles {
    /// `None` removes it.
    pub fn write(&mut self, path: &FilePath, bytes: Option<Vec<u8>>) {
        let known = self.files.get(&path.key());
        let at = known.map_or(0, |known| known.at + i64::from(bytes.is_some()));
        self.files.insert(path.key(), Written { bytes, at });
        self.wake();
    }

    fn seen(&self, key: &str) -> Option<(u64, i64)> {
        let written = self.files.get(key)?;
        let bytes = written.bytes.as_ref()?;
        Some((bytes.len() as u64, written.at))
    }

    pub fn stat(&self, path: &VfsPath) -> Result<Entry, PluginError> {
        let name = path.segments.last().cloned();
        let name = name.unwrap_or_else(|| PathSegment::Text(path.root_id.clone()));
        let Some((size, at)) = self.seen(&FilePath(path.clone()).key()) else {
            let (PathSegment::Text(name) | PathSegment::Bytes(name)) = name;
            let message = format!("'{name}' does not exist");
            return Err(failure(ErrorCode::NotFound, message));
        };
        Ok(Entry {
            name,
            kind: EntryKind::File,
            size: Some(size),
            mtime_ms: Some(at),
            child_count: None,
            writable: None,
        })
    }

    pub fn read(
        &self,
        path: &VfsPath,
        offset: u64,
        length: Option<u64>,
    ) -> Result<Vec<u8>, PluginError> {
        self.stat(path)?;
        let written = self.files.get(&FilePath(path.clone()).key());
        let bytes = written.and_then(|written| written.bytes.as_deref());
        let most = |number: u64| usize::try_from(number).unwrap_or(usize::MAX);
        let bytes = bytes.unwrap_or_default().iter().skip(most(offset));
        Ok(bytes
            .take(length.map_or(usize::MAX, most))
            .copied()
            .collect())
    }

    /// Begins a question and answers its number.
    pub fn ask(&mut self, paths: &[VfsPath]) -> u64 {
        let keys: Vec<_> = paths
            .iter()
            .map(|path| FilePath(path.clone()).key())
            .collect();
        self.told.retain(|key, _| keys.contains(key));
        self.question += 1;
        self.wake();
        self.question
    }

    /// What a question answers now; nothing while it has to wait.
    pub fn news(
        &mut self,
        paths: &[VfsPath],
        question: u64,
        waker: &Waker,
    ) -> Option<Vec<FileChange>> {
        if paths.is_empty() || question != self.question {
            return Some(vec![]);
        }
        let mut news = vec![];
        for path in paths {
            let key = FilePath(path.clone()).key();
            let now = self.seen(&key);
            if self.told.insert(key, now) != Some(now) {
                let entry = self.stat(path);
                news.push(FileChange {
                    path: path.clone(),
                    problem: entry.as_ref().err().cloned(),
                    entry: entry.ok(),
                });
            }
        }
        if news.is_empty() {
            self.waiting.push(waker.clone());
            return None;
        }
        Some(news)
    }

    fn wake(&mut self) {
        self.waiting.drain(..).for_each(Waker::wake);
    }
}
