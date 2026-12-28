//! The files of an open screen: serves `files.stat`, `files.readFile` and `files.changes` of its running call.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use fdash_application::ports::{ByteRange, ManagedProcess};
use fdash_application::screens::{MAX_WATCHED_FILES, ScreenFiles, ScreenLink, Sight};
use fdash_contracts::plugin_runtime::{
    ErrorCode, FileChange, FileRef, FilesReadFileParams, PluginError, VfsPath as RuntimePath,
};
use fdash_contracts::{REST_MS, Wire as _, rest_after_look};
use fdash_domain::{DomainError, DomainErrorCode, Entry, VfsPath};
use fdash_json::Json;
use tokio::sync::{Semaphore, watch};
use tokio::time::{Instant, sleep_until, timeout};

use super::host_imports::unsupported;
use crate::plugins::host_calls::HostCall;
use crate::plugins::mapping::{
    from_runtime_path, to_runtime_entry, to_runtime_error, to_runtime_path,
};
use crate::plugins::runtime_peer::runtime_error;
use crate::plugins::stream_bytes::pump;

/// Files that one screen reads at a time; more wait for one of them.
const READS_AT_ONCE: usize = 8;
const READ_WAITS: Duration = Duration::from_secs(10);
/// The rest for a page that never says whether the user sees the screen: enough to hear of a change, and little work for
/// a disk when nobody looks.
const UNSAID_REST: Duration = Duration::from_secs(30);

/// A screen that runs, with what it has open.
#[derive(Debug)]
pub(super) struct RunningScreen {
    pub(super) link: Arc<ScreenLink>,
    reads: Arc<Semaphore>,
    /// The number of the last `files.changes`, which ends the one before.
    asked: watch::Sender<u64>,
    watched: Mutex<Watched>,
}

#[derive(Debug, Default)]
struct Watched {
    /// What the plugin was told last of each file.
    told: HashMap<VfsPath, Told>,
    /// When the last round of looks ended, and how long it took.
    looked: Option<(Instant, Duration)>,
}

/// What makes a file another one. Its identity is among it: a new file may have the size and the time of the old one.
#[derive(Debug, PartialEq, Eq)]
enum Told {
    There {
        size: Option<u64>,
        mtime_ms: i64,
        identity: Option<String>,
    },
    Problem(DomainErrorCode),
}

impl Told {
    fn of(found: &Result<Entry, DomainError>) -> Self {
        match found {
            Ok(entry) => Self::There {
                size: entry.size,
                mtime_ms: entry.mtime_ms,
                identity: entry.identity.clone(),
            },
            Err(error) => Self::Problem(error.code),
        }
    }
}

impl RunningScreen {
    pub(super) fn new(link: Arc<ScreenLink>) -> Self {
        Self {
            link,
            reads: Arc::new(Semaphore::new(READS_AT_ONCE)),
            asked: watch::Sender::default(),
            watched: Mutex::default(),
        }
    }

    /// Serves a `files` import; what a screen does not have is `unsupported`.
    pub(super) async fn serve_files(
        &self,
        process: &dyn ManagedProcess,
        call: HostCall,
    ) -> Result<Json, PluginError> {
        let method = call.method();
        let files = self.link.files().ok_or_else(|| unsupported(method))?;
        let work = async {
            match call {
                HostCall::FilesStat(stat) => {
                    let path = path_of(stat.path)?;
                    let entry = files.stat(&path, 0).await.map_err(told)?;
                    Ok(to_runtime_entry(&entry).to_json())
                }
                HostCall::FilesReadFile(read) => self.read(&**files, process, read).await,
                HostCall::FilesChanges(asked) => {
                    let changes = self.changes(&**files, asked.paths).await?;
                    let changes = changes.iter().map(FileChange::to_json);
                    Ok(Json::List(changes.collect()))
                }
                _ => Err(unsupported(method)),
            }
        };
        tokio::select! {
            answer = work => answer,
            () = self.link.closed() => {
                let message = "The screen is closed".to_owned();
                Err(runtime_error(ErrorCode::Cancelled, message))
            }
        }
    }

    /// Answers the stream that the bytes come on. It ends with the screen.
    async fn read(
        &self,
        files: &dyn ScreenFiles,
        process: &dyn ManagedProcess,
        read: FilesReadFileParams,
    ) -> Result<Json, PluginError> {
        let FileRef::Path(path) = read.file else {
            return Err(unsupported("files.readFile"));
        };
        let path = path_of(path.val)?;
        let reads = Arc::clone(&self.reads).acquire_owned();
        let permit = timeout(READ_WAITS, reads).await.ok().and_then(Result::ok);
        let permit = permit.ok_or_else(|| {
            let message = format!("The screen reads {READS_AT_ONCE} files already");
            runtime_error(ErrorCode::Timeout, message)
        })?;
        let start = read.offset.unwrap_or(0);
        let end = read.length.map(|length| start.saturating_add(length));
        let bytes = files.read(&path, ByteRange { start, end }).await;
        let bytes = bytes.map_err(told)?;
        let stream = process.open_stream();
        let id = stream.id();
        let link = Arc::clone(&self.link);
        tokio::spawn(async move {
            tokio::select! {
                () = pump(bytes, stream) => {}
                () = link.closed() => {}
            }
            drop(permit);
        });
        Ok(id.into())
    }

    /// Waits until one of the files is another than the plugin was told last. The next call ends this one without news.
    async fn changes(
        &self,
        files: &dyn ScreenFiles,
        paths: Vec<RuntimePath>,
    ) -> Result<Vec<FileChange>, PluginError> {
        if paths.len() > MAX_WATCHED_FILES {
            let message = format!("A screen watches at most {MAX_WATCHED_FILES} files");
            return Err(runtime_error(ErrorCode::InvalidInput, message));
        }
        let paths = paths.into_iter().map(path_of);
        let paths: Vec<_> = paths.collect::<Result<_, _>>()?;
        let mut asked = self.asked.subscribe();
        self.asked.send_modify(|asked| *asked += 1);
        let own = *asked.borrow_and_update();
        // A file that is opened again later is a new one.
        self.watched().told.retain(|path, _| paths.contains(path));
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        tokio::select! {
            // It fails only without its sender, which `self` holds.
            _ = asked.wait_for(|asked| *asked != own) => Ok(Vec::new()),
            news = self.news(files, &paths) => Ok(news),
        }
    }

    async fn news(&self, files: &dyn ScreenFiles, paths: &[VfsPath]) -> Vec<FileChange> {
        let is_new = |path: &&VfsPath| !self.watched().told.contains_key(*path);
        let new: Vec<_> = paths.iter().filter(is_new).cloned().collect();
        let mut news = self.look(files, &new).await;
        while news.is_empty() {
            self.rested().await;
            let began = Instant::now();
            news = self.look(files, paths).await;
            let ended = Instant::now();
            self.watched().looked = Some((ended, ended - began));
        }
        news
    }

    /// Waits until the files may be looked at again: never while nobody sees the screen, and at once when it is seen again.
    async fn rested(&self) {
        loop {
            let sight = self.link.in_sight().await;
            let looked = self.watched().looked;
            let Some((ended, took)) = looked else {
                return;
            };
            let took = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
            let rest = Duration::from_millis(rest_after_look(took));
            let rest = match sight {
                Sight::Unsaid => rest.max(UNSAID_REST),
                Sight::Seen | Sight::Hidden => rest,
            };
            tokio::select! {
                () = sleep_until(ended + rest) => return,
                _ = self.link.sight_other_than(sight) => {}
            }
        }
    }

    /// Looks at one after another and answers those that are not as they were told. They count as told then.
    async fn look(&self, files: &dyn ScreenFiles, paths: &[VfsPath]) -> Vec<FileChange> {
        let max_age_ms = i64::try_from(REST_MS).unwrap_or_default();
        let mut found = Vec::with_capacity(paths.len());
        for path in paths {
            found.push((path, files.stat(path, max_age_ms).await));
        }
        let mut watched = self.watched();
        let mut news = Vec::new();
        for (path, found) in found {
            let now = Told::of(&found);
            if watched.told.get(path) == Some(&now) {
                continue;
            }
            watched.told.insert(path.clone(), now);
            news.push(FileChange {
                path: to_runtime_path(path),
                entry: found.as_ref().ok().map(to_runtime_entry),
                problem: found.err().map(told),
            });
        }
        news
    }

    fn watched(&self) -> MutexGuard<'_, Watched> {
        self.watched.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn path_of(path: RuntimePath) -> Result<VfsPath, PluginError> {
    from_runtime_path(path).map_err(told)
}

#[expect(clippy::needless_pass_by_value, reason = "it is given to `map_err`")]
fn told(error: DomainError) -> PluginError {
    to_runtime_error(&error)
}
