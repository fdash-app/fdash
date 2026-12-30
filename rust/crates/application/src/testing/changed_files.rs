//! The kept changed files, in memory.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use fdash_domain::{ChangedFileId, DomainError, DomainErrorCode, UserId, VfsPath};

use super::recording::lock;
use crate::changed_files::missing;
use crate::ports::{ChangedFile, ChangedFileStore, KeptStep, KeptText};

/// Like the tables `changed_files` and `changed_file_steps`.
#[derive(Debug, Default)]
pub struct InMemoryChangedFileStore {
    files: Mutex<HashMap<ChangedFileId, (ChangedFile, KeptText)>>,
    is_full: AtomicBool,
}

impl InMemoryChangedFileStore {
    /// From now on the disk is full, or has room again.
    pub fn set_full(&self, is_full: bool) {
        self.is_full.store(is_full, Ordering::SeqCst);
    }

    fn check_room(&self) -> Result<(), DomainError> {
        if self.is_full.load(Ordering::SeqCst) {
            return Err(DomainError::new(
                DomainErrorCode::NoSpace,
                "The disk is full",
            ));
        }
        Ok(())
    }

    fn those(&self, is_wanted: impl Fn(&ChangedFile) -> bool) -> Vec<ChangedFile> {
        let files = lock(&self.files);
        let files = files.values().map(|(file, _)| file);
        let mut wanted: Vec<_> = files.filter(|file| is_wanted(file)).cloned().collect();
        wanted.sort_by_key(|file| std::cmp::Reverse(file.changed_at));
        wanted
    }
}

#[async_trait]
impl ChangedFileStore for InMemoryChangedFileStore {
    async fn list(&self, owner: &UserId) -> Result<Vec<ChangedFile>, DomainError> {
        Ok(self.those(|file| file.owner_id == *owner))
    }

    async fn find(&self, id: &ChangedFileId) -> Result<Option<ChangedFile>, DomainError> {
        Ok(lock(&self.files).get(id).map(|(file, _)| file.clone()))
    }

    async fn at_path(
        &self,
        owner: &UserId,
        path: &VfsPath,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let at = self.those(|file| file.owner_id == *owner && file.path == *path);
        Ok(at.into_iter().next())
    }

    async fn saving(&self) -> Result<Vec<ChangedFile>, DomainError> {
        Ok(self.those(|file| file.saving.is_some()))
    }

    async fn text(&self, id: &ChangedFileId) -> Result<Option<KeptText>, DomainError> {
        Ok(lock(&self.files).get(id).map(|(_, text)| text.clone()))
    }

    async fn create(
        &self,
        file: &ChangedFile,
        text: &KeptText,
        replaces: Option<&ChangedFileId>,
    ) -> Result<bool, DomainError> {
        self.check_room()?;
        let known = self.at_path(&file.owner_id, &file.path).await?;
        if known.is_some_and(|known| Some(&known.id) != replaces) {
            return Ok(false);
        }
        let mut files = lock(&self.files);
        if let Some(replaced) = replaces {
            files.remove(replaced);
        }
        files.insert(file.id.clone(), (file.clone(), text.clone()));
        Ok(true)
    }

    async fn update(&self, file: &ChangedFile, more: &[KeptStep]) -> Result<(), DomainError> {
        self.check_room()?;
        let mut files = lock(&self.files);
        let kept = files.get_mut(&file.id);
        let (known, text) = kept.ok_or_else(|| missing(&file.id))?;
        *known = file.clone();
        text.steps.extend_from_slice(more);
        Ok(())
    }

    async fn rebase(&self, file: &ChangedFile, original: &[u8]) -> Result<(), DomainError> {
        self.check_room()?;
        let mut files = lock(&self.files);
        let kept = files.get_mut(&file.id);
        let (known, text) = kept.ok_or_else(|| missing(&file.id))?;
        *known = file.clone();
        text.original = original.to_vec();
        text.steps
            .retain(|kept| kept.step.number > file.original.step);
        Ok(())
    }

    async fn remove(&self, id: &ChangedFileId) -> Result<(), DomainError> {
        lock(&self.files).remove(id);
        Ok(())
    }

    async fn touch(
        &self,
        owner: &UserId,
        ids: &[ChangedFileId],
        now: i64,
    ) -> Result<(), DomainError> {
        let mut files = lock(&self.files);
        for (file, _) in files.values_mut() {
            if file.owner_id == *owner && ids.contains(&file.id) {
                file.used_at = now;
            }
        }
        Ok(())
    }

    async fn unused(&self, used_before: i64) -> Result<Vec<ChangedFile>, DomainError> {
        Ok(self.those(|file| file.is_unused(used_before)))
    }
}
