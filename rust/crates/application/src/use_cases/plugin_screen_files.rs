//! What an open screen reads, for its plugin and the user who opened it (ADR-0050).

use std::sync::Arc;

use async_trait::async_trait;
use fdash_domain::{DomainError, Entry, UserIdentity, VfsPath};

use super::UseCaseDeps;
use crate::ports::{AccessAction, ByteRange, ByteSource, ReadOptions, VfsProvider};
use crate::screens::ScreenFiles;

/// A screen stays open for hours, so what was allowed when it was opened is asked again at each use.
#[derive(Debug)]
pub(super) struct FilesForScreen {
    pub(super) deps: Arc<UseCaseDeps>,
    pub(super) plugin_id: String,
    pub(super) identity: UserIdentity,
}

impl FilesForScreen {
    async fn file(
        &self,
        path: &VfsPath,
        max_age_ms: i64,
    ) -> Result<(Arc<dyn VfsProvider>, Entry), DomainError> {
        let (deps, identity) = (&self.deps, &self.identity);
        let action = AccessAction::Read;
        deps.check_plugin(identity, action, &self.plugin_id).await?;
        deps.check_reads_files(&self.plugin_id).await?;
        let looks = Some((deps.screens.looks(), max_age_ms));
        deps.followed_file(identity, path, looks).await
    }
}

#[async_trait]
impl ScreenFiles for FilesForScreen {
    async fn stat(&self, path: &VfsPath, max_age_ms: i64) -> Result<Entry, DomainError> {
        let (_, entry) = self.file(path, max_age_ms).await?;
        // Its name is the one the plugin knows it by, not that of what a link leads to.
        let path = path.clone();
        Ok(Entry { path, ..entry })
    }

    async fn read(&self, path: &VfsPath, range: ByteRange) -> Result<ByteSource, DomainError> {
        let (provider, entry) = self.file(path, 0).await?;
        let options = ReadOptions {
            range: Some(range),
            at_most: true,
            now: false,
        };
        Ok(provider.read(&entry.path, options).await?.data)
    }
}
