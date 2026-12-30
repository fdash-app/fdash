//! Which changed files the open clients show.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fdash_domain::{ChangedFileId, UserId};

use crate::ports::ChangedFile;

#[derive(Debug, Default)]
pub(super) struct InUse(Mutex<Shown>);

#[derive(Debug, Default)]
struct Shown {
    last: u64,
    clients: HashMap<u64, (UserId, Vec<ChangedFileId>)>,
}

/// What one client shows; dropped when it shows something else or goes away.
#[derive(Debug)]
pub struct ShownChangedFiles {
    all: Arc<InUse>,
    number: u64,
}

impl InUse {
    pub(super) fn show(
        all: &Arc<Self>,
        owner: UserId,
        ids: Vec<ChangedFileId>,
    ) -> ShownChangedFiles {
        let number = {
            let mut shown = all.locked();
            shown.last += 1;
            let number = shown.last;
            shown.clients.insert(number, (owner, ids));
            number
        };
        let all = Arc::clone(all);
        ShownChangedFiles { all, number }
    }

    pub(super) fn shown(&self) -> Vec<(UserId, Vec<ChangedFileId>)> {
        self.locked().clients.values().cloned().collect()
    }

    /// Whether a client of its user shows the file.
    pub(super) fn has(&self, file: &ChangedFile) -> bool {
        let shown = self.locked();
        let mut shown = shown.clients.values();
        shown.any(|(owner, ids)| *owner == file.owner_id && ids.contains(&file.id))
    }

    fn locked(&self) -> MutexGuard<'_, Shown> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for ShownChangedFiles {
    fn drop(&mut self) {
        self.all.locked().clients.remove(&self.number);
    }
}
