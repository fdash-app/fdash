//! The files of a screen under test, in memory. They answer as the core does: a question tells what differs from what was told last.
use std::collections::BTreeMap;
use std::task::Waker;

use crate::bindings::host::fdash::plugin::files::FileChange;
use crate::screen::file::{FilePath, display};
use crate::types::{Entry, EntryKind, ErrorCode, PathSegment, PluginError, VfsPath};
use crate::{TextEncoding, failure};

struct Written {
    /// Nothing while the file is not there.
    bytes: Option<Vec<u8>>,
    path: FilePath,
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
        let written = Written {
            bytes,
            path: path.clone(),
            at,
        };
        self.files.insert(path.key(), written);
        self.wake();
    }

    fn seen(&self, key: &str) -> Option<(u64, i64)> {
        let written = self.files.get(key)?;
        let bytes = written.bytes.as_ref()?;
        Some((bytes.len() as u64, written.at))
    }

    /// All files of its folder by their names.
    pub fn beside(&self, path: &FilePath) -> Vec<FilePath> {
        let folder = |path: &FilePath| {
            let mut folder = path.clone();
            folder.0.segments.pop();
            folder.key()
        };
        let there = self
            .files
            .values()
            .filter(|written| written.bytes.is_some());
        let own = folder(path);
        let mut beside: Vec<_> = there.map(|written| written.path.clone()).collect();
        beside.retain(|other| folder(other) == own);
        beside.sort_by_key(|path| display(&path.name()));
        beside
    }

    pub fn stat(&self, path: &VfsPath) -> Result<Entry, PluginError> {
        let name = FilePath(path.clone()).name();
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

/// The text of a file as fdash decodes it, for what is certain: a byte order mark decides and is left out, and what is valid UTF-8 is
/// UTF-8, unless one of them is `chosen`. Any other file is refused, so that a test never passes with a text that fdash reads otherwise.
pub(super) fn decoded(
    bytes: Vec<u8>,
    chosen: Option<TextEncoding>,
) -> Result<(TextEncoding, String), PluginError> {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let (units, odd) = bytes.as_chunks::<2>();
        let units = units.iter().map(|two| unit(*two));
        let broken = (!odd.is_empty()).then_some(char::REPLACEMENT_CHARACTER);
        let text = char::decode_utf16(units).map(|it| it.unwrap_or(char::REPLACEMENT_CHARACTER));
        text.chain(broken).collect()
    };
    match chosen {
        None => {}
        Some(encoding @ TextEncoding::Utf8) => {
            return Ok((encoding, String::from_utf8_lossy(&bytes).into_owned()));
        }
        Some(encoding @ TextEncoding::Utf16le) => {
            return Ok((encoding, utf16(&bytes, u16::from_le_bytes)));
        }
        Some(encoding @ TextEncoding::Utf16be) => {
            return Ok((encoding, utf16(&bytes, u16::from_be_bytes)));
        }
        Some(encoding) => {
            let message =
                format!("The test harness has no letters of {encoding:?}; fdash reads it");
            return Err(failure(ErrorCode::Unsupported, message));
        }
    }
    match bytes.as_slice() {
        [0xff, 0xfe, text @ ..] => {
            return Ok((TextEncoding::Utf16le, utf16(text, u16::from_le_bytes)));
        }
        [0xfe, 0xff, text @ ..] => {
            return Ok((TextEncoding::Utf16be, utf16(text, u16::from_be_bytes)));
        }
        _ => {}
    }
    let Ok(text) = String::from_utf8(bytes) else {
        let message = "The test harness reads a text only in UTF-8, or in UTF-16 with a byte order mark; fdash also finds out other encodings";
        return Err(failure(ErrorCode::Unsupported, message));
    };
    let text = text
        .strip_prefix('\u{feff}')
        .map(str::to_owned)
        .unwrap_or(text);
    Ok((TextEncoding::Utf8, text))
}
