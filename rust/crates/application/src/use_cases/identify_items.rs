//! Which items of fdash paths of the system are, for files of the system's clipboard (desktop app).

use std::ffi::OsStr;
use std::sync::Arc;

use fdash_domain::{DomainError, UserIdentity, VfsPath};

use super::UseCaseDeps;
use crate::ports::ItemLocator;

/// Not one of [`super::UseCases`]: what the core API serves must not know a real path.
#[derive(Debug, Clone)]
pub struct IdentifyItems {
    deps: Arc<UseCaseDeps>,
    locator: Arc<dyn ItemLocator>,
}

impl IdentifyItems {
    pub fn new(deps: Arc<UseCaseDeps>, locator: Arc<dyn ItemLocator>) -> Self {
        Self { deps, locator }
    }

    /// The item at `os_path`, which is there and may be read; `None` when it is in no root.
    ///
    /// Errors: `NOT_FOUND` when nothing is there; `OUTSIDE_ROOT` when a link on the way leads out of
    /// the root; those of [`ItemLocator::item_at`] and of the access check.
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        os_path: &OsStr,
    ) -> Result<Option<VfsPath>, DomainError> {
        let Some(path) = self.locator.item_at(os_path)? else {
            return Ok(None);
        };
        let provider = self.deps.readable_provider(identity, &path).await?;
        // The item itself: a link is one, wherever it leads; one on the way must stay in the root.
        provider.stat(&path).await?;
        Ok(Some(path))
    }
}
