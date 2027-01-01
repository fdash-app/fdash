//! Notices that a disk came or went and tells the clients to read the roots again (ADR-0066).

use std::sync::{Arc, Mutex, PoisonError};

use crate::CoreEvent;
use crate::ports::{Drives, EventPublisher};

/// Looks at what the system knows of its disks; whoever starts the core says how often.
#[derive(Debug)]
pub struct RootsWatch {
    drives: Arc<dyn Drives>,
    events: Arc<dyn EventPublisher>,
    /// What the last look saw.
    seen: Mutex<Option<u64>>,
}

impl RootsWatch {
    pub fn new(drives: Arc<dyn Drives>, events: Arc<dyn EventPublisher>) -> Self {
        Self {
            drives,
            events,
            seen: Mutex::default(),
        }
    }

    /// Tells of a change since the look before; the first look has none to compare with.
    pub async fn look(&self) {
        let now = self.drives.state().await;
        let before = self
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(now);
        if before.is_some_and(|before| before != now) {
            self.events.publish(CoreEvent::RootsChanged);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use async_trait::async_trait;
    use fdash_domain::RootId;

    use super::RootsWatch;
    use crate::CoreEvent;
    use crate::ports::{Drive, DrivePlace, Drives};
    use crate::testing::RecordingEventPublisher;

    #[derive(Debug, Default)]
    struct Counted(AtomicU64);

    #[async_trait]
    impl Drives for Counted {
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

        async fn state(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }

        async fn disk(&self, _: &Path) -> Option<u64> {
            None
        }
    }

    #[tokio::test]
    async fn tells_of_each_change_once_and_not_of_what_was_there_first() {
        let drives = Arc::new(Counted::default());
        let events = Arc::new(RecordingEventPublisher::default());
        let watch = RootsWatch::new(drives.clone(), events.clone());
        watch.look().await;
        watch.look().await;
        assert_eq!(events.events.all(), [] as [CoreEvent; 0]);
        drives.0.store(7, Ordering::SeqCst);
        watch.look().await;
        watch.look().await;
        assert_eq!(events.events.all(), [CoreEvent::RootsChanged]);
    }
}
