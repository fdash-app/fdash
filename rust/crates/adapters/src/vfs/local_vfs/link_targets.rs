//! Tells of the links of a listing where they lead, without waiting long for a disk that does not answer.

use std::ffi::{OsStr, OsString};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use fdash_domain::{Entry, EntryKind, Symlink};
use fdash_os::fs::{Folder, ItemKind, LinkAhead};

use super::super::awake_disk::DiskUse;
use super::super::platform_names::os_name;
use super::LocalVfs;
use super::place::Place;

/// A target that takes longer than this is not waited for.
const LOOK_WAIT: Duration = Duration::from_secs(1);
/// After so many targets that were not waited for, a listing looks at no further one.
const MOST_UNANSWERED: usize = 2;
/// With so many looks of a root still waiting for an answer, none is started.
const MOST_STUCK: usize = 16;

type Answer = io::Result<LinkAhead>;

/// Looks at the target of the link of this name.
type Look = Box<dyn FnMut(&OsStr) -> Answer + Send>;

/// A thread that looks at one target after another, so that its caller can stop waiting.
#[derive(Debug)]
struct Looker {
    asks: Sender<OsString>,
    answers: Receiver<Answer>,
}

impl Looker {
    fn start(mut look: Look, stuck: Arc<AtomicUsize>) -> Option<Self> {
        let (asks, asked) = channel::<OsString>();
        let (answer, answers) = channel::<Answer>();
        let serve = move || {
            for name in asked {
                if answer.send(look(&name)).is_err() {
                    // Nobody waited for this answer.
                    stuck.fetch_sub(1, Ordering::Relaxed);
                    return;
                }
            }
        };
        std::thread::Builder::new().spawn(serve).ok()?;
        Some(Self { asks, answers })
    }
}

/// The looks of one listing.
#[derive(Debug, Default)]
pub(super) struct LinkLooks {
    looker: Option<Looker>,
    unanswered: usize,
}

impl LinkLooks {
    /// Where the link `name` leads, as `look` tells it; none when it leads nowhere, in a circle, or nobody answered
    /// within `wait`.
    fn ask(
        &mut self,
        look: impl FnOnce() -> Look,
        name: &OsStr,
        stuck: &Arc<AtomicUsize>,
        wait: Duration,
    ) -> Option<LinkAhead> {
        if self.unanswered >= MOST_UNANSWERED || stuck.load(Ordering::Relaxed) >= MOST_STUCK {
            return None;
        }
        if self.looker.is_none() {
            self.looker = Looker::start(look(), Arc::clone(stuck));
        }
        let looker = self.looker.as_ref()?;
        looker.asks.send(name.to_os_string()).ok()?;
        match looker.answers.recv_timeout(wait) {
            Ok(answer) => answer.ok(),
            Err(RecvTimeoutError::Timeout) => {
                self.unanswered += 1;
                // Counted before the channel closes, so that the thread takes it back after.
                stuck.fetch_add(1, Ordering::Relaxed);
                self.looker = None;
                None
            }
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

impl LocalVfs {
    /// Fills in, for each link among `entries`, the items of the folder at `place`, where it leads in the storage and
    /// what is there.
    pub(super) fn tell_links(&self, looks: &mut LinkLooks, place: &Place, entries: &mut [Entry]) {
        let links = entries.iter_mut();
        for entry in links.filter(|entry| entry.kind == EntryKind::Symlink) {
            let name = entry.path.name();
            let Some(name) = name.and_then(|name| os_name(name, &entry.path).ok()) else {
                continue;
            };
            let look = || {
                let folder = || {
                    let folder: Arc<Folder> = Arc::clone(&place.folder);
                    Box::new(move |name: &OsStr| folder.link_ahead(name)) as Look
                };
                looks.ask(folder, &name, &self.stuck_looks, LOOK_WAIT)
            };
            let ahead = self.disk.call_each(DiskUse::Metadata, &place.key, look);
            entry.symlink = Some(match ahead {
                Some(ahead) => Symlink {
                    target: self.places.item_at(&ahead.target),
                    target_kind: kind_of(ahead.kind),
                },
                None => Symlink::default(),
            });
        }
    }
}

const fn kind_of(kind: ItemKind) -> Option<EntryKind> {
    match kind {
        ItemKind::File => Some(EntryKind::File),
        ItemKind::Folder => Some(EntryKind::Directory),
        ItemKind::Other => Some(EntryKind::Other),
        ItemKind::Link => None,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use fdash_os::fs::{ItemKind, LinkAhead};

    use super::{LinkLooks, Look, MOST_UNANSWERED};

    /// A look that answers for `near` and waits for its release for every other name, as for a server that is gone.
    #[test]
    fn a_target_that_does_not_answer_is_not_waited_for_and_after_two_no_other_is_asked() {
        let (release, waiting) = channel::<()>();
        let waiting = Arc::new(std::sync::Mutex::new(waiting));
        let asked = Arc::new(AtomicUsize::new(0));
        let look = || {
            let (waiting, asked) = (Arc::clone(&waiting), Arc::clone(&asked));
            Box::new(move |name: &OsStr| {
                asked.fetch_add(1, Ordering::SeqCst);
                if name != "near" {
                    let waiting = waiting
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let _released = waiting.recv();
                }
                let (target, kind) = (name.into(), ItemKind::File);
                Ok(LinkAhead { target, kind })
            }) as Look
        };
        let stuck = Arc::new(AtomicUsize::new(0));
        let mut looks = LinkLooks::default();
        let wait = Duration::from_millis(50);
        let mut ask = |name: &str| looks.ask(look, OsStr::new(name), &stuck, wait).is_some();
        assert!(ask("near"));
        assert!(!ask("gone"));
        assert_eq!(stuck.load(Ordering::SeqCst), 1);
        assert!(!ask("gone too"));
        assert_eq!(MOST_UNANSWERED, 2);
        let before = asked.load(Ordering::SeqCst);
        assert!(!ask("near"));
        assert_eq!(asked.load(Ordering::SeqCst), before);
        drop(release);
    }
}
