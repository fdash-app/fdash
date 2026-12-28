//! The files that a screen listens to: looks at each of them for itself, and tells what is another than before.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use fdash_application::screens::{ScreenFiles, ScreenLink, Sight};
use fdash_contracts::plugin_runtime::FileChange;
use fdash_contracts::{REST_MS, rest_after_look};
use fdash_domain::{DomainError, DomainErrorCode, Entry, VfsPath};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::time::{Instant, sleep_until};

use super::screen_files::told;
use crate::plugins::mapping::{to_runtime_entry, to_runtime_path};

/// Files of one screen that are looked at at a time. One that never answers holds one of these places, and no other file.
const LOOKS_AT_ONCE: usize = 8;
/// The rest for a page that never says whether the user sees the screen: enough to hear of a change, and little work for
/// a disk when nobody looks.
const UNSAID_REST: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub(super) struct WatchedFiles {
    link: Arc<ScreenLink>,
    places: Arc<Semaphore>,
    /// What the screen has on its way to a disk. A look counts until it ends, also when its file is watched no more.
    disk_calls: Arc<Semaphore>,
    shared: Arc<Shared>,
}

/// Where the looks on their way bring what they find.
#[derive(Debug, Default)]
struct Shared {
    files: Mutex<Vec<Watched>>,
    /// How many looks have ended.
    ended: watch::Sender<u64>,
}

#[derive(Debug)]
struct Watched {
    path: VfsPath,
    /// What the plugin was told last.
    told: Option<Told>,
    /// What the last look found, until it is compared with that.
    found: Option<Result<Entry, DomainError>>,
    /// When the last look ended, and how long it took.
    looked: Option<(Instant, Duration)>,
    /// When the look began that has not ended yet, and its place, which is free again when the file is watched no more.
    looking: Option<(Instant, OwnedSemaphorePermit)>,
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

impl WatchedFiles {
    pub(super) fn new(link: Arc<ScreenLink>, disk_calls: Arc<Semaphore>) -> Self {
        Self {
            link,
            disk_calls,
            places: Arc::new(Semaphore::new(LOOKS_AT_ONCE)),
            shared: Arc::default(),
        }
    }

    /// Watches these and no others. A file that comes back later is a new one.
    pub(super) fn only(&self, paths: &[VfsPath]) {
        let mut files = self.shared.files();
        files.retain(|file| paths.contains(&file.path));
        for path in paths {
            if !files.iter().any(|file| file.path == *path) {
                files.push(Watched::new(path.clone()));
            }
        }
    }

    /// Waits until one of them is another than the plugin was told last.
    pub(super) async fn news(&self, files: &Arc<dyn ScreenFiles>) -> Vec<FileChange> {
        let mut ended = self.shared.ended.subscribe();
        loop {
            ended.borrow_and_update();
            let news = self.shared.take_news();
            if !news.is_empty() {
                return news;
            }
            let sight = self.link.sight();
            let (next, is_full) = self.look(files, sight);
            let is_due = async {
                match next {
                    Some(next) => sleep_until(next).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                // It fails only without its sender, which `self` holds.
                _ = ended.changed() => {}
                () = is_due => {}
                // Only to hear that there is room: the next round takes it.
                _ = self.disk_calls.acquire(), if is_full => {}
                _ = self.link.sight_other_than(sight) => {}
            }
        }
    }

    /// Begins to look at the files whose rest is over, and answers when that of the next one is. One that finds no place
    /// waits for a look to end. The one that waited longest comes first: on a slow disk the others would never have a turn.
    /// The second value: some wait because the screen has too much on its way to a disk.
    fn look(&self, files: &Arc<dyn ScreenFiles>, sight: Sight) -> (Option<Instant>, bool) {
        let now = Instant::now();
        let (mut next, mut is_full) = (None::<Instant>, false);
        let mut watched = self.shared.files();
        let mut in_turn: Vec<_> = watched.iter_mut().collect();
        in_turn.sort_by_key(|file| file.looked.map(|(ended, _)| ended));
        for file in in_turn {
            let Some(due) = file.due(now, sight) else {
                continue;
            };
            if due > now {
                next = Some(next.map_or(due, |next| next.min(due)));
                continue;
            }
            let Ok(place) = Arc::clone(&self.places).try_acquire_owned() else {
                continue;
            };
            let Ok(disk_call) = Arc::clone(&self.disk_calls).try_acquire_owned() else {
                is_full = true;
                break;
            };
            file.looking = Some((now, place));
            let (path, files) = (file.path.clone(), Arc::clone(files));
            let (link, shared) = (Arc::clone(&self.link), Arc::clone(&self.shared));
            tokio::spawn(async move {
                let max_age_ms = i64::try_from(REST_MS).unwrap_or_default();
                tokio::select! {
                    found = files.stat(&path, max_age_ms) => shared.found(&path, now, found),
                    () = link.closed() => {}
                }
                drop(disk_call);
            });
        }
        (next, is_full)
    }
}

impl Watched {
    const fn new(path: VfsPath) -> Self {
        Self {
            path,
            told: None,
            found: None,
            looked: None,
            looking: None,
        }
    }

    fn began(&self) -> Option<Instant> {
        self.looking.as_ref().map(|(began, _)| *began)
    }

    /// When to look at it: at once when it is new, never while a look is on its way or nobody sees the screen.
    fn due(&self, now: Instant, sight: Sight) -> Option<Instant> {
        if self.looking.is_some() {
            return None;
        }
        let Some((ended, took)) = self.looked else {
            return Some(now);
        };
        let took = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
        let rest = Duration::from_millis(rest_after_look(took));
        match sight {
            Sight::Hidden => None,
            Sight::Seen => Some(ended + rest),
            Sight::Unsaid => Some(ended + rest.max(UNSAID_REST)),
        }
    }
}

impl Shared {
    /// A look that `began` then has ended. Its file may be watched no more, or anew.
    fn found(&self, path: &VfsPath, began: Instant, found: Result<Entry, DomainError>) {
        let mut files = self.files();
        let mut own = files.iter_mut().filter(|file| file.path == *path);
        if let Some(file) = own.find(|file| file.began() == Some(began)) {
            let now = Instant::now();
            file.looking = None;
            file.looked = Some((now, now - began));
            file.found = Some(found);
        }
        drop(files);
        self.ended.send_modify(|ended| *ended += 1);
    }

    /// The files that are not as they were told. They count as told then.
    fn take_news(&self) -> Vec<FileChange> {
        let mut news = Vec::new();
        for file in &mut *self.files() {
            let Some(found) = file.found.take() else {
                continue;
            };
            let now = Told::of(&found);
            if file.told.as_ref() == Some(&now) {
                continue;
            }
            file.told = Some(now);
            news.push(FileChange {
                path: to_runtime_path(&file.path),
                entry: found.as_ref().ok().map(to_runtime_entry),
                problem: found.err().map(told),
            });
        }
        news
    }

    fn files(&self) -> MutexGuard<'_, Vec<Watched>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
