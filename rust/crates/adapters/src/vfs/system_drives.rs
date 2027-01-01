//! The disks of this machine (ADR-0044, ADR-0066).

use std::collections::HashMap;
use std::fmt;
use std::hash::{DefaultHasher, Hasher as _};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use fdash_application::ports::{Changed, Drive, DrivePlace, Drives, Volume, Watching};
use fdash_domain::{DomainError, RootId};
use futures_util::future::join_all;
use tokio::sync::OwnedMutexGuard;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::disk_identity::{assign, identity_id, is_identity_id};
use super::drive_paths::is_same_place;
use super::drive_watch::{Listener, Watch, listen, tell};
use crate::system::run_blocking;

/// How long the drives may take to say what is on them, all together for a listing.
const ANSWER_LIMIT: Duration = Duration::from_secs(1);

/// What to call a disk that is taken out and not known any more.
const ABSENT_LABEL: &str = "USB disk";

/// A place that has something in it, as the system knows it without asking the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connected {
    pub place: DrivePlace,
    /// A USB stick or disk, or a card.
    pub removable: bool,
    pub identity: Identity,
}

/// Where the identity of the file system comes from, which the id of a removable disk is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identity {
    /// It keeps the id of its place.
    None,
    /// The number of the disk, once the drive has told it.
    OfDisk,
    /// Known without asking.
    Named(String),
}

/// What is connected now; asks no disk.
type Look = Arc<dyn Fn() -> Vec<Connected> + Send + Sync>;
/// A number that changes with what is connected; asks no disk.
type State = Arc<dyn Fn() -> u64 + Send + Sync>;
/// Asks what is on the drive at a path; none when nothing is in it.
type Ask = Arc<dyn Fn(&Path) -> io::Result<Option<Volume>> + Send + Sync>;

/// Runs until the drive answers; tells the number of its disk.
type Question = JoinHandle<Result<Option<u64>, DomainError>>;

/// Asks the system for its drives, and each drive on a thread of its own what is on it. A drive that
/// hangs is not asked again before it answered, and no listing waits for one that was late the last time.
pub struct SystemDrives {
    places: Vec<DrivePlace>,
    connected: Look,
    state: State,
    ask: Ask,
    known: Arc<Mutex<HashMap<RootId, Known>>>,
    /// Which place had the id of which identity.
    held: Mutex<HashMap<RootId, RootId>>,
    /// Counts the answers that came after their listing.
    late: Arc<AtomicU64>,
    watch: Watch,
    /// A late answer is told to it: nobody would look.
    listener: Listener,
}

#[derive(Debug, Default)]
struct Known {
    answer: Answer,
    /// Taken while it owes an answer: one question at a time.
    turn: Arc<tokio::sync::Mutex<()>>,
    /// It was late for the last listing that asked it. Until it is quick again its last answer is shown.
    is_slow: bool,
}

#[derive(Debug, Default, Clone)]
enum Answer {
    #[default]
    None,
    Empty,
    Holds(Volume),
}

impl fmt::Debug for SystemDrives {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = formatter.debug_struct("SystemDrives");
        shown.field("known", &self.known).finish_non_exhaustive()
    }
}

impl SystemDrives {
    /// The drives with the letters `A` to `Z`.
    #[cfg(windows)]
    pub fn new() -> Result<Self, DomainError> {
        let (places, connected, state) = super::windows_drives::letters()?;
        let ask = |path: &Path| {
            let volume = fdash_os::fs::volume_at(path)?;
            Ok(volume.map(|volume| Volume {
                disk: volume.device,
                name: volume.name,
                writable: volume.writable,
                stores_links: volume.stores_links,
            }))
        };
        // A drive may be empty, and nobody looks at this process. The workers inherit it.
        fdash_os::process::no_error_dialogs();
        Ok(
            Self::with_disks(places, connected, state, ask)
                .watched_by(super::windows_drives::watch),
        )
    }

    /// Linux has one tree, and each mounted disk beside it.
    #[cfg(unix)]
    pub fn new() -> Result<Self, DomainError> {
        let (places, connected, state, ask) = super::unix_drives::mounted()?;
        let drives = Self::with_disks(places, connected, state, ask);
        Ok(drives.watched_by(super::unix_drives::watch))
    }

    /// Disks of their places that stay, which `connected` and `ask` tell about.
    pub fn with(
        places: Vec<DrivePlace>,
        connected: impl Fn() -> Vec<RootId> + Send + Sync + 'static,
        ask: impl Fn(&Path) -> io::Result<Option<Volume>> + Send + Sync + 'static,
    ) -> Self {
        let connected = Arc::new(connected);
        let all = places.clone();
        let looked = Arc::clone(&connected);
        let look = move || {
            let there = looked();
            let places = all.iter().filter(|place| there.contains(&place.id));
            let plain = |place: &DrivePlace| Connected {
                place: place.clone(),
                removable: false,
                identity: Identity::None,
            };
            places.map(plain).collect()
        };
        Self::with_disks(places, look, move || hash_of(&connected()), ask)
    }

    /// `places` are known without a disk; `connected` tells what is there now, which may be more, and `state`
    /// changes with it.
    pub fn with_disks(
        places: Vec<DrivePlace>,
        connected: impl Fn() -> Vec<Connected> + Send + Sync + 'static,
        state: impl Fn() -> u64 + Send + Sync + 'static,
        ask: impl Fn(&Path) -> io::Result<Option<Volume>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            places,
            connected: Arc::new(connected),
            state: Arc::new(state),
            ask: Arc::new(ask),
            known: Arc::default(),
            held: Mutex::default(),
            late: Arc::default(),
            // Of disks that a caller says, the system tells nothing.
            watch: Box::new(|_| Ok(Box::new(()))),
            listener: Listener::default(),
        }
    }

    /// Has `watch` tell when a disk comes or goes.
    #[must_use]
    pub fn watched_by(
        mut self,
        watch: impl Fn(Changed) -> io::Result<Watching> + Send + Sync + 'static,
    ) -> Self {
        self.watch = Box::new(watch);
        self
    }

    /// Asks a drive that owes no answer, which `turn` proves. Tells the number of its disk.
    fn ask(&self, place: &DrivePlace, turn: OwnedMutexGuard<()>) -> Question {
        let (ask, known) = (Arc::clone(&self.ask), Arc::clone(&self.known));
        let (id, path) = (place.id.clone(), place.os_path.clone());
        // Spawned: the thread goes on when nobody waits any more.
        tokio::spawn(run_blocking(move || {
            let answer = match ask(&path) {
                Ok(Some(volume)) => Answer::Holds(volume),
                Ok(None) => Answer::Empty,
                // It is there, but locked or not formatted: opening it says so.
                Err(_) => Answer::Holds(Volume::default()),
            };
            let disk = match &answer {
                Answer::Holds(volume) => volume.disk,
                Answer::None | Answer::Empty => None,
            };
            lock(&known).entry(id).or_default().answer = answer;
            drop(turn);
            Ok(disk)
        }))
    }

    /// Asks a drive for a listing, unless it still owes an answer, and notes whether it is late. Returns
    /// what to wait for.
    fn ask_for_listing(&self, one: &Connected) -> Option<JoinHandle<()>> {
        let place = &one.place;
        let (turn, was_slow, before) = {
            let mut known = lock(&self.known);
            let known = known.entry(place.id.clone()).or_default();
            (
                Arc::clone(&known.turn).try_lock_owned().ok()?,
                known.is_slow,
                known.answer.clone(),
            )
        };
        let mut question = self.ask(place, turn);
        let (known, id) = (Arc::clone(&self.known), place.id.clone());
        let (late, listener) = (Arc::clone(&self.late), Arc::clone(&self.listener));
        let identity = one.identity.clone();
        let noted = tokio::spawn(async move {
            let is_slow = timeout(ANSWER_LIMIT, &mut question).await.is_err();
            lock(&known).entry(id.clone()).or_default().is_slow = is_slow;
            if is_slow || was_slow {
                // The listing is gone without it. It is news only where it says something else than that
                // listing showed: else a drive that is always slow would have the roots read for ever.
                tokio::spawn(async move {
                    if is_slow {
                        let _answered = question.await;
                    }
                    let after = lock(&known).get(&id).map(|known| known.answer.clone());
                    let after = after.unwrap_or_default();
                    if shown_of(&before, &identity) != shown_of(&after, &identity) {
                        late.fetch_add(1, Ordering::SeqCst);
                        tell(&listener);
                    }
                });
            }
        });
        (!was_slow).then_some(noted)
    }

    async fn look(&self) -> Vec<Connected> {
        let connected = Arc::clone(&self.connected);
        let looked = run_blocking(move || Ok::<_, DomainError>(connected())).await;
        looked.unwrap_or_default()
    }

    /// Asks the drives of `asked`, which are among those connected, and tells which of them are disks.
    async fn answers(&self, asked: &[Connected]) -> Vec<Drive> {
        join_all(asked.iter().filter_map(|one| self.ask_for_listing(one))).await;
        let shown = shown(asked, &lock(&self.known));
        let found: Vec<_> = shown
            .iter()
            .map(|(one, _, identity)| (one.place.id.clone(), identity.clone()))
            .collect();
        let ids = assign(&found, &mut lock(&self.held));
        let drives = ids
            .into_iter()
            .zip(shown)
            .map(|(id, (one, volume, _))| Drive {
                id,
                os_path: one.place.os_path.clone(),
                label: one.place.label.clone(),
                removable: one.removable,
                volume,
            });
        drives.collect()
    }

    fn is_place(&self, id: &RootId) -> bool {
        self.places.iter().any(|place| place.id == *id)
    }
}

#[async_trait]
impl Drives for SystemDrives {
    fn places(&self) -> Vec<DrivePlace> {
        self.places.clone()
    }

    fn absent_label(&self, id: &RootId) -> Option<String> {
        is_identity_id(id).then(|| ABSENT_LABEL.to_owned())
    }

    async fn present(&self) -> Vec<Drive> {
        let connected = self.look().await;
        // Another drive may come to the place of one that is gone.
        lock(&self.known).retain(|id, known| {
            known.turn.try_lock().is_err() || connected.iter().any(|one| one.place.id == *id)
        });
        self.answers(&connected).await
    }

    async fn beyond_places(&self) -> Vec<Drive> {
        let mut asked = self.look().await;
        asked.retain(|one| one.identity != Identity::None || !self.is_place(&one.place.id));
        self.answers(&asked).await
    }

    fn watch(&self, changed: Changed) -> Result<Watching, DomainError> {
        listen(&self.watch, &self.listener, changed)
    }

    async fn state(&self) -> u64 {
        let state = Arc::clone(&self.state);
        let looked = run_blocking(move || Ok::<_, DomainError>(state())).await;
        hash_of(&(looked.unwrap_or_default(), self.late.load(Ordering::SeqCst)))
    }

    async fn disk(&self, os_path: &Path) -> Option<u64> {
        let mut places = self.places.iter();
        let place = places.find(|place| is_same_place(&place.os_path, os_path));
        let place = if let Some(place) = place {
            place.clone()
        } else {
            // A disk mounted beside the places. One with an identity needs no number: its id says which it is,
            // and the number of a device is another one after each time it is plugged in.
            let mounted = self
                .look()
                .await
                .into_iter()
                .find(|one| one.identity == Identity::None && one.place.os_path == os_path);
            mounted?.place
        };
        let turn = Arc::clone(&lock(&self.known).entry(place.id.clone()).or_default().turn);
        // An open question may be about the disk before this one, so its answer is only waited for.
        let answered = async { self.ask(&place, turn.lock_owned().await).await };
        timeout(ANSWER_LIMIT, answered).await.ok()?.ok()?.ok()?
    }
}

/// What a listing shows of a drive that has given this answer; none when it is not shown.
fn shown_of(answer: &Answer, identity: &Identity) -> Option<Volume> {
    match answer {
        Answer::Empty => None,
        Answer::Holds(volume) => Some(volume.clone()),
        // Not before it said which disk it is: its id is not known yet.
        Answer::None if *identity == Identity::OfDisk => None,
        Answer::None => Some(Volume::default()),
    }
}

/// What of the connected is a disk to show: with what is on it, and the id that its identity gives.
fn shown<'a>(
    connected: &'a [Connected],
    known: &HashMap<RootId, Known>,
) -> Vec<(&'a Connected, Volume, Option<RootId>)> {
    let drives = connected.iter().filter_map(|one| {
        let answer = known.get(&one.place.id).map(|known| &known.answer);
        let volume = shown_of(answer.unwrap_or(&Answer::None), &one.identity)?;
        let identity = match &one.identity {
            Identity::None => None,
            Identity::OfDisk => volume
                .disk
                .and_then(|disk| identity_id(&format!("{disk:08x}"))),
            Identity::Named(name) => identity_id(name),
        };
        Some((one, volume, identity))
    });
    drives.collect()
}

pub(super) fn hash_of(value: &impl std::hash::Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
