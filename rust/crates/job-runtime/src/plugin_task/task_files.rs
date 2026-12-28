//! The files a plugin task may read.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use fdash_adapters::plugins::mapping::{from_runtime_path, to_runtime_entry, to_runtime_error};
use fdash_adapters::plugins::{
    DecodedReader, HostCall, PluginProcess, from_runtime_encoding, runtime_error, send_bytes,
    to_runtime_encoding,
};
use fdash_application::list_all_entries_blocking;
use fdash_application::ports::{
    BlockingRoots, BlockingVfs, ByteRange, ByteReader, CancelSignal, ListOptions, OutgoingStream,
    ReadOptions,
};
use fdash_contracts::plugin_runtime::{
    self as runtime, ErrorCode, FileRef, FilesReadFileParams, Listing, PluginError, TextBytes,
};
use fdash_contracts::{Json, Wire as _};
use fdash_domain::{DomainError, DomainErrorCode, Entry, EntryKind, VfsPath};

/// Entries per `files.listDir` page, so a page stays a small message.
const LIST_PAGE_SIZE: usize = 1_000;

/// Listings kept between the pages of a `files.listDir`, so a folder of n entries is read once, not
/// once per page. A plugin that stops paging early leaves its listing here until newer ones push it
/// out.
const OPEN_LISTINGS: usize = 4;

/// Which provider serves a path, or why the plugin may not read it. A plugin task gets the roots its
/// registry holds; a plugin operation only its inputs, mounted ones included.
type Scope<'a> =
    Box<dyn Fn(&VfsPath) -> Result<Arc<dyn BlockingVfs>, DomainError> + Send + Sync + 'a>;

/// The roots of a job; no mounts.
pub(crate) fn roots_scope(roots: Arc<dyn BlockingRoots>) -> Scope<'static> {
    Box::new(move |path| {
        if path.mount().is_some() {
            let message = "Plugin tasks cannot read inside archives yet";
            return Err(DomainError::new(DomainErrorCode::Unsupported, message));
        }
        roots.provider(path.root_id()).map_err(|_| {
            let message = "The plugin may not read this root";
            DomainError::new(DomainErrorCode::PermissionDenied, message)
        })
    })
}

/// The `files` host import (ADR-0024): read-only access to what the scope allows. Bytes go over a
/// binary stream that a thread fills while the plugin reads.
pub(crate) struct TaskFiles<'a> {
    scope: Scope<'a>,
    signal: CancelSignal,
    /// Hears the bytes of every file read, as they are read.
    counted: Arc<dyn Fn(u64) + Send + Sync>,
    /// The roots a plan could change; `None` when the plugin is not told.
    writable_roots: Option<HashSet<String>>,
    /// Listings whose later pages are still to come, oldest first.
    listings: Mutex<Vec<(VfsPath, Arc<[Entry]>)>>,
}

impl fmt::Debug for TaskFiles<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("TaskFiles").finish_non_exhaustive()
    }
}

impl<'a> TaskFiles<'a> {
    pub(crate) fn new(
        scope: Scope<'a>,
        signal: CancelSignal,
        counted: Arc<dyn Fn(u64) + Send + Sync>,
    ) -> Self {
        Self {
            scope,
            signal,
            counted,
            writable_roots: None,
            listings: Mutex::default(),
        }
    }

    /// Tells the plugin of each folder it asks about whether it lies in one of `roots`.
    pub(crate) fn with_writable_roots(mut self, roots: &[String]) -> Self {
        self.writable_roots = Some(roots.iter().cloned().collect());
        self
    }

    /// Serves a `files` import of a task or an operation; `None` for any other.
    pub(crate) fn serve(
        &self,
        plugin: &PluginProcess,
        call: &HostCall,
    ) -> Option<Result<Json, PluginError>> {
        Some(match call {
            HostCall::FilesStat(stat) => {
                let entry = self.stat(stat.path.clone());
                entry.map(|entry| entry.to_json())
            }
            HostCall::FilesListDir(list) => {
                let cursor = list.cursor.as_ref().map(|cursor| cursor.to_string_lossy());
                let listing = self.list_dir(list.path.clone(), cursor.as_deref());
                listing.map(|listing| listing.to_json())
            }
            HostCall::FilesReadFile(read) => match &read.file {
                FileRef::Path(path) => self.read(plugin, &path.val, read),
                FileRef::Given(_) => return None,
            },
            HostCall::FilesReadText(read) => match &read.file {
                FileRef::Path(path) => self.read_text(plugin, &path.val, read.encoding),
                FileRef::Given(_) => return None,
            },
            _ => return None,
        })
    }

    fn stat(&self, path: runtime::VfsPath) -> Result<runtime::Entry, PluginError> {
        let (vfs, at) = self.resolve(path)?;
        let entry = vfs.stat(&at).map_err(|error| to_runtime_error(&error))?;
        let roots = self.writable_roots.as_ref();
        let roots = roots.filter(|_| entry.kind == EntryKind::Directory);
        Ok(runtime::Entry {
            writable: roots.map(|roots| roots.contains(at.root_id().as_str())),
            ..to_runtime_entry(&entry)
        })
    }

    fn list_dir(
        &self,
        path: runtime::VfsPath,
        cursor: Option<&str>,
    ) -> Result<Listing, PluginError> {
        let (vfs, at) = self.resolve(path)?;
        let start: usize = cursor.map_or(Ok(0), str::parse).map_err(|_| {
            let message = "Unknown listing cursor";
            runtime_error(ErrorCode::InvalidInput, message)
        })?;
        let kept = self.take_listing(&at);
        let all = match kept.filter(|_| start > 0) {
            Some(all) => Ok(all),
            None => self.list_all(&*vfs, &at),
        };
        let all = all.map_err(|error| to_runtime_error(&error))?;
        let end = start.saturating_add(LIST_PAGE_SIZE);
        let page = all.iter().skip(start).take(LIST_PAGE_SIZE);
        let entries = page.map(to_runtime_entry).collect();
        let cursor = (end < all.len()).then(|| end.to_string().into());
        if cursor.is_some() {
            let mut listings = self.listings();
            listings.push((at, all));
            if listings.len() > OPEN_LISTINGS {
                listings.remove(0);
            }
        }
        Ok(Listing { entries, cursor })
    }

    /// The whole folder: a mount's provider may hand out pages of its own size.
    fn list_all(&self, vfs: &dyn BlockingVfs, at: &VfsPath) -> Result<Arc<[Entry]>, DomainError> {
        let options = ListOptions {
            signal: Some(self.signal.clone()),
            ..ListOptions::default()
        };
        list_all_entries_blocking(vfs, at, options).map(Into::into)
    }

    /// Answers the stream that the bytes come on.
    fn read(
        &self,
        plugin: &PluginProcess,
        path: &runtime::VfsPath,
        read: &FilesReadFileParams,
    ) -> Result<Json, PluginError> {
        let start = read.offset.unwrap_or(0);
        let end = read.length.map(|length| start.saturating_add(length));
        let mut data = self.opened(path, ByteRange { start, end })?;
        let counted = Arc::clone(&self.counted);
        let id = self.send(plugin, move |stream, signal| {
            // The plugin hears of a failure from the stream, which is aborted.
            let _sent = send_bytes(&mut *data, stream, signal, |bytes| counted(bytes));
        })?;
        Ok(id.into())
    }

    /// The text of a file, decoded on its way.
    fn read_text(
        &self,
        plugin: &PluginProcess,
        path: &runtime::VfsPath,
        chosen: Option<runtime::TextEncoding>,
    ) -> Result<Json, PluginError> {
        let whole = ByteRange {
            start: 0,
            end: None,
        };
        let data = CountedReader {
            data: self.opened(path, whole)?,
            counted: Arc::clone(&self.counted),
        };
        let decoded = DecodedReader::open(data, chosen.map(from_runtime_encoding));
        let (encoding, mut text) = decoded.map_err(|error| to_runtime_error(&error))?;
        let utf8 = self.send(plugin, move |stream, signal| {
            let _sent = send_bytes(&mut text, stream, signal, |_| ());
        })?;
        let encoding = to_runtime_encoding(encoding);
        let utf8 = utf8.into();
        Ok(TextBytes { encoding, utf8 }.to_json())
    }

    fn opened(
        &self,
        path: &runtime::VfsPath,
        range: ByteRange,
    ) -> Result<Box<dyn ByteReader>, PluginError> {
        let (vfs, at) = self.resolve(path.clone())?;
        let options = ReadOptions {
            range: Some(range),
            at_most: true,
            now: false,
        };
        let content = vfs.read(&at, options);
        Ok(content.map_err(|error| to_runtime_error(&error))?.data)
    }

    /// Lets a thread fill a new stream to the plugin, and answers its number.
    fn send(
        &self,
        plugin: &PluginProcess,
        fill: impl FnOnce(Box<dyn OutgoingStream>, &CancelSignal) + Send + 'static,
    ) -> Result<u32, PluginError> {
        let stream = plugin.open_stream();
        let id = stream.id();
        let signal = self.signal.clone();
        // Not waited for: a plugin may leave the rest of a file unread.
        let pump = thread::Builder::new().name("plugin file".to_owned());
        let started = pump.spawn(move || fill(stream, &signal));
        started.map_err(|error| runtime_error(ErrorCode::IoError, error.to_string()))?;
        Ok(id)
    }

    fn resolve(
        &self,
        path: runtime::VfsPath,
    ) -> Result<(Arc<dyn BlockingVfs>, VfsPath), PluginError> {
        let at = from_runtime_path(path).map_err(|error| to_runtime_error(&error))?;
        let vfs = (self.scope)(&at).map_err(|error| to_runtime_error(&error))?;
        Ok((vfs, at))
    }

    fn take_listing(&self, at: &VfsPath) -> Option<Arc<[Entry]>> {
        let mut listings = self.listings();
        let index = listings.iter().position(|(path, _)| path == at)?;
        Some(listings.remove(index).1)
    }

    fn listings(&self) -> MutexGuard<'_, Vec<(VfsPath, Arc<[Entry]>)>> {
        self.listings.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Tells how many bytes of a file were read.
struct CountedReader {
    data: Box<dyn ByteReader>,
    counted: Arc<dyn Fn(u64) + Send + Sync>,
}

impl fmt::Debug for CountedReader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CountedReader")
            .finish_non_exhaustive()
    }
}

impl ByteReader for CountedReader {
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize, DomainError> {
        let length = self.data.read(buffer)?;
        (self.counted)(length as u64);
        Ok(length)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fdash_adapters::plugins::mapping::to_runtime_path;
    use fdash_application::ports::CancelSource;
    use fdash_application::testing::{FakeClock, InMemoryRootRegistry, InMemoryVfs, test_path};
    use fdash_contracts::plugin_runtime::ErrorCode;

    use super::{TaskFiles, roots_scope};

    #[test]
    fn a_task_learns_whether_a_folder_can_be_changed() {
        let root = |id: &str| {
            let vfs = InMemoryVfs::new(&test_path(id), Arc::new(FakeClock::new(1)));
            vfs.seed_file("/in/f", "x");
            Arc::new(vfs)
        };
        let roots = Arc::new(InMemoryRootRegistry::new([root("/media"), root("/films")]));
        let signal = CancelSource::new().signal();
        let files = TaskFiles::new(roots_scope(roots), signal, Arc::new(|_| ()));
        let writable = |files: &TaskFiles<'_>, path: &str| {
            let entry = files.stat(to_runtime_path(&test_path(path)));
            entry.expect("an entry").writable
        };
        // An operation is not told.
        assert_eq!(writable(&files, "/media/in"), None);
        let files = files.with_writable_roots(&["media".to_owned()]);
        assert_eq!(writable(&files, "/media/in"), Some(true));
        assert_eq!(writable(&files, "/films/in"), Some(false));
        assert_eq!(writable(&files, "/films"), Some(false));
        assert_eq!(writable(&files, "/media/in/f"), None);
        let listed = files.list_dir(to_runtime_path(&test_path("/media")), None);
        assert_eq!(listed.expect("a listing").entries[0].writable, None);
    }

    #[test]
    fn a_listing_ends_when_the_job_is_cancelled() {
        let clock = Arc::new(FakeClock::new(1));
        let media = InMemoryVfs::new(&test_path("/media"), clock).with_page_size(4);
        for index in 0..10 {
            media.seed_file(&format!("/many/f{index}"), "x");
        }
        let roots = Arc::new(InMemoryRootRegistry::new([Arc::new(media)]));
        let cancel = CancelSource::new();
        let files = TaskFiles::new(roots_scope(roots), cancel.signal(), Arc::new(|_| ()));
        let list = || files.list_dir(to_runtime_path(&test_path("/media/many")), None);
        assert_eq!(list().unwrap().entries.len(), 10);
        cancel.cancel();
        assert_eq!(list().unwrap_err().code, ErrorCode::Cancelled);
    }
}
