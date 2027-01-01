//! Tells the clients to read the roots again when a disk came or went (ADR-0066).

use std::sync::Arc;
use std::time::Duration;

use fdash_domain::DomainError;
use tokio::sync::Notify;
use tokio::time::sleep;

use crate::CoreEvent;
use crate::ports::{Drives, EventPublisher, Watching};

/// When the disks are looked at after a message, each wait after the one before. A letter may be given a
/// moment after its volume has arrived; the first wait also joins the messages that come together.
const SETTLE: [Duration; 6] = [
    Duration::from_millis(250),
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

/// Waits for the word of the system; between the messages nothing is looked at.
#[derive(Debug)]
pub struct RootsWatch {
    drives: Arc<dyn Drives>,
    events: Arc<dyn EventPublisher>,
    /// Keeps one message that came while nobody waited.
    told: Arc<Notify>,
    /// The state the clients know of.
    seen: u64,
    _watching: Watching,
}

impl RootsWatch {
    /// Begins to watch; what is there now is nothing new.
    pub async fn start(
        drives: Arc<dyn Drives>,
        events: Arc<dyn EventPublisher>,
    ) -> Result<Self, DomainError> {
        let told = Arc::new(Notify::new());
        let tell = Arc::clone(&told);
        let watching = drives.watch(Arc::new(move || tell.notify_one()))?;
        // After the watch has begun, so that no change falls between.
        let seen = drives.state().await;
        Ok(Self {
            drives,
            events,
            told,
            seen,
            _watching: watching,
        })
    }

    /// Runs until it is dropped, which ends the watch.
    pub async fn run(mut self) {
        loop {
            self.told.notified().await;
            self.settle().await;
        }
    }

    /// Looks at each wait and tells of each difference: a letter may show before the name of its volume, and
    /// another disk of the same hub a moment later. A message that comes meanwhile is kept for after.
    async fn settle(&mut self) {
        for wait in SETTLE {
            sleep(wait).await;
            let now = self.drives.state().await;
            if now != self.seen {
                self.seen = now;
                self.events.publish(CoreEvent::RootsChanged);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use async_trait::async_trait;
    use fdash_domain::{DomainError, RootId};
    use tokio::time::sleep;

    use super::RootsWatch;
    use crate::CoreEvent;
    use crate::ports::{Changed, Drive, DrivePlace, Drives, Watching};
    use crate::testing::RecordingEventPublisher;

    #[derive(Default)]
    struct Told {
        state: AtomicU64,
        looks: AtomicUsize,
        changed: Mutex<Option<Changed>>,
    }

    #[derive(Default, Clone)]
    struct Fake(Arc<Told>);

    impl std::fmt::Debug for Fake {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("Fake")
        }
    }

    /// Dropped with the watch.
    #[derive(Debug)]
    struct Guard(Fake);

    impl Drop for Guard {
        fn drop(&mut self) {
            *self.0.0.changed.lock().unwrap() = None;
        }
    }

    impl Fake {
        fn tell(&self) {
            let changed = self.0.changed.lock().unwrap().clone();
            if let Some(changed) = changed {
                changed();
            }
        }

        fn is_watched(&self) -> bool {
            self.0.changed.lock().unwrap().is_some()
        }
    }

    #[async_trait]
    impl Drives for Fake {
        fn places(&self) -> Vec<DrivePlace> {
            Vec::new()
        }

        fn absent_label(&self, _: &RootId) -> Option<String> {
            None
        }

        async fn present(&self) -> Vec<Drive> {
            Vec::new()
        }

        async fn beyond_places(&self) -> Vec<Drive> {
            Vec::new()
        }

        fn watch(&self, changed: Changed) -> Result<Watching, DomainError> {
            *self.0.changed.lock().unwrap() = Some(changed);
            Ok(Box::new(Guard(self.clone())))
        }

        async fn state(&self) -> u64 {
            self.0.looks.fetch_add(1, Ordering::SeqCst);
            self.0.state.load(Ordering::SeqCst)
        }

        async fn disk(&self, _: &Path) -> Option<u64> {
            None
        }
    }

    async fn started() -> (
        Fake,
        Arc<RecordingEventPublisher>,
        tokio::task::JoinHandle<()>,
    ) {
        let drives = Fake::default();
        let events = Arc::new(RecordingEventPublisher::default());
        let watch = RootsWatch::start(Arc::new(drives.clone()), events.clone())
            .await
            .unwrap();
        (drives, events, tokio::spawn(watch.run()))
    }

    /// Long enough for every wait of a message.
    async fn later() {
        sleep(Duration::from_mins(1)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn tells_once_of_messages_that_come_together_and_looks_at_nothing_without_one() {
        let (drives, events, _task) = started().await;
        sleep(Duration::from_hours(1)).await;
        assert_eq!(drives.0.looks.load(Ordering::SeqCst), 1);
        drives.0.state.store(7, Ordering::SeqCst);
        drives.tell();
        drives.tell();
        sleep(Duration::from_millis(100)).await;
        drives.tell();
        later().await;
        assert_eq!(events.events.all(), [CoreEvent::RootsChanged]);
    }

    #[tokio::test(start_paused = true)]
    async fn says_nothing_of_a_message_without_a_change() {
        let (drives, events, _task) = started().await;
        drives.tell();
        later().await;
        assert_eq!(events.events.all(), [] as [CoreEvent; 0]);
        // The start, and one look after each wait.
        assert_eq!(drives.0.looks.load(Ordering::SeqCst), 7);
    }

    #[tokio::test(start_paused = true)]
    async fn waits_for_a_letter_that_is_given_later() {
        let (drives, events, _task) = started().await;
        drives.tell();
        sleep(Duration::from_millis(1500)).await;
        assert_eq!(events.events.all(), [] as [CoreEvent; 0]);
        drives.0.state.store(7, Ordering::SeqCst);
        later().await;
        assert_eq!(events.events.all(), [CoreEvent::RootsChanged]);
    }

    #[tokio::test(start_paused = true)]
    async fn tells_again_of_a_name_that_comes_after_the_letter() {
        let (drives, events, _task) = started().await;
        drives.0.state.store(7, Ordering::SeqCst);
        drives.tell();
        sleep(Duration::from_millis(600)).await;
        assert_eq!(events.events.all(), [CoreEvent::RootsChanged]);
        drives.0.state.store(8, Ordering::SeqCst);
        later().await;
        assert_eq!(
            events.events.all(),
            [CoreEvent::RootsChanged, CoreEvent::RootsChanged]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn ends_the_watch_when_it_ends() {
        let (drives, _events, task) = started().await;
        assert!(drives.is_watched());
        task.abort();
        let _cancelled = task.await;
        assert!(!drives.is_watched());
    }
}
