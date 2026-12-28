//! What the last looks at files answered, for those who watch them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use fdash_domain::{DomainError, Entry, VfsPath};
use tokio::sync::Mutex as TurnMutex;

use crate::ports::{Clock, VfsProvider};

/// Keeps the answers for a moment, so that several screens with one file ask its disk once.
#[derive(Debug)]
pub(crate) struct FileLooks {
    clock: Arc<dyn Clock>,
    looks: Mutex<HashMap<VfsPath, Arc<Look>>>,
}

#[derive(Debug)]
struct Look {
    /// When it was answered.
    at: AtomicI64,
    /// Held by who looks; the others wait for the answer.
    answer: TurnMutex<Option<Result<Entry, DomainError>>>,
}

/// An answer older than this is of no use to any caller.
const KEPT_MS: i64 = 1_000;

impl FileLooks {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        let looks = Mutex::default();
        Self { clock, looks }
    }

    /// `VfsProvider::stat`, or an answer to it that is younger than `max_age_ms`, at most a second. Whether the caller may
    /// see the file is not asked here.
    pub(crate) async fn stat(
        &self,
        provider: &dyn VfsProvider,
        path: &VfsPath,
        max_age_ms: i64,
    ) -> Result<Entry, DomainError> {
        let look = self.look_at(path);
        let mut answer = look.answer.lock().await;
        let age = self.clock.elapsed() - look.at.load(Ordering::Acquire);
        if let Some(known) = answer.as_ref().filter(|_| age < max_age_ms) {
            return known.clone();
        }
        let found = provider.stat(path).await;
        look.at.store(self.clock.elapsed(), Ordering::Release);
        *answer = Some(found.clone());
        found
    }

    /// Lets go of what nobody uses any more.
    fn look_at(&self, path: &VfsPath) -> Arc<Look> {
        let now = self.clock.elapsed();
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        looks.retain(|_, look| {
            Arc::strong_count(look) > 1 || now - look.at.load(Ordering::Acquire) < KEPT_MS
        });
        let new = || {
            let (at, answer) = (AtomicI64::new(now), TurnMutex::default());
            Arc::new(Look { at, answer })
        };
        Arc::clone(looks.entry(path.clone()).or_insert_with(new))
    }
}
