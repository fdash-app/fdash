//! The files of an open screen: serves `files.stat`, `files.readFile` and `files.changes` of its running call.

use std::sync::Arc;
use std::time::Duration;

use fdash_application::ports::{ByteRange, ManagedProcess};
use fdash_application::screens::{MAX_WATCHED_FILES, ScreenFiles, ScreenLink};
use fdash_contracts::Wire as _;
use fdash_contracts::plugin_runtime::{
    ErrorCode, FileChange, FileRef, FilesReadFileParams, PluginError, VfsPath as RuntimePath,
};
use fdash_domain::{DomainError, VfsPath};
use fdash_json::Json;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::time::{Instant, timeout_at};

use super::host_imports::unsupported;
use super::watched_files::WatchedFiles;
use crate::plugins::host_calls::HostCall;
use crate::plugins::mapping::{from_runtime_path, to_runtime_entry, to_runtime_error};
use crate::plugins::runtime_peer::runtime_error;
use crate::plugins::stream_bytes::pump;

/// Files that one screen reads or asks about at a time; more wait for one of them.
const READS_AT_ONCE: usize = 8;
const READ_WAITS: Duration = Duration::from_secs(10);
/// All that a screen may have on its way to a disk, reads and looks, those given up included until they end. Fewer than
/// the threads for the files of a root (`FileThreads`): a screen whose files all hang leaves some to the user.
pub(super) const DISK_CALLS_AT_ONCE: usize = 12;

/// A screen that runs, with what it has open.
#[derive(Debug)]
pub(super) struct RunningScreen {
    pub(super) link: Arc<ScreenLink>,
    reads: Arc<Semaphore>,
    disk_calls: Arc<Semaphore>,
    /// The number of the last `files.changes`, which ends the one before.
    asked: watch::Sender<u64>,
    watched: WatchedFiles,
}

impl RunningScreen {
    pub(super) fn new(link: Arc<ScreenLink>) -> Self {
        let disk_calls = Arc::new(Semaphore::new(DISK_CALLS_AT_ONCE));
        Self {
            watched: WatchedFiles::new(Arc::clone(&link), Arc::clone(&disk_calls)),
            link,
            disk_calls,
            reads: Arc::new(Semaphore::new(READS_AT_ONCE)),
            asked: watch::Sender::default(),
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
                    let _permit = self.permit().await?;
                    let entry = files.stat(&path, 0).await.map_err(told)?;
                    Ok(to_runtime_entry(&entry).to_json())
                }
                HostCall::FilesReadFile(read) => self.read(&**files, process, read).await,
                HostCall::FilesChanges(asked) => {
                    let changes = self.changes(files, asked.paths).await?;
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

    async fn permit(&self) -> Result<[OwnedSemaphorePermit; 2], PluginError> {
        let until = Instant::now() + READ_WAITS;
        let take = async |from: &Arc<Semaphore>, message: String| {
            let permit = timeout_at(until, Arc::clone(from).acquire_owned()).await;
            let permit = permit.ok().and_then(Result::ok);
            permit.ok_or_else(|| runtime_error(ErrorCode::Timeout, message))
        };
        let full = format!("The screen reads {READS_AT_ONCE} files already");
        let read = take(&self.reads, full).await?;
        let hangs = "Too many files of the screen do not answer".to_owned();
        Ok([read, take(&self.disk_calls, hangs).await?])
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
        let permit = self.permit().await?;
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
        files: &Arc<dyn ScreenFiles>,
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
        self.watched.only(&paths);
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        tokio::select! {
            // It fails only without its sender, which `self` holds.
            _ = asked.wait_for(|asked| *asked != own) => Ok(Vec::new()),
            news = self.watched.news(files) => Ok(news),
        }
    }
}

fn path_of(path: RuntimePath) -> Result<VfsPath, PluginError> {
    from_runtime_path(path).map_err(told)
}

#[expect(clippy::needless_pass_by_value, reason = "it is given to `map_err`")]
pub(super) fn told(error: DomainError) -> PluginError {
    to_runtime_error(&error)
}
