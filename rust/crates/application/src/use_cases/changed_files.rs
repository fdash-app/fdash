//! The kept changed files of the user (ADR-0061): listed, read, claimed by another view and discarded.

use fdash_domain::{ChangedFileId, DomainError, PlanId, UserIdentity};

use super::UseCaseDeps;
use crate::ChangedFileEnd;
use crate::changed_files::{SaveState, conflict};
use crate::ports::{
    AccessAction, AccessResource, ChangedFile, ChangedFileClaim, KeptOriginal, KeptStep,
};

impl UseCaseDeps {
    /// The changes that are kept are the user's own data, whatever file they are of.
    pub(super) async fn check_changed_files(
        &self,
        identity: &UserIdentity,
        action: AccessAction,
    ) -> Result<(), DomainError> {
        let resource = AccessResource::Settings(identity.id.clone());
        self.access.check(identity, action, resource).await
    }
}

/// All that is kept of a user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptChangedFiles {
    /// The last one changed first.
    pub files: Vec<ChangedFile>,
    /// Those that an open client shows now.
    pub in_use: Vec<ChangedFileId>,
}

use_case! {
    /// What the user has changed and not saved, the last one changed first.
    ListChangedFiles
}

impl ListChangedFiles {
    pub async fn execute(&self, identity: &UserIdentity) -> Result<KeptChangedFiles, DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Read)
            .await?;
        let files = &deps.changed_files;
        let mut kept = Vec::new();
        for file in files.store().list(&identity.id).await? {
            if file.saving.is_none() {
                kept.push(file);
                continue;
            }
            let _lock = files.lock(&file.id).await;
            if let Some(file) = files.store().find(&file.id).await? {
                kept.extend(files.settled_or_stored(file).await);
            }
        }
        let in_use = files.in_use(&identity.id);
        Ok(KeptChangedFiles {
            files: kept,
            in_use,
        })
    }
}

/// What is kept of a file, but its original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFileContent {
    pub file: ChangedFile,
    pub steps: Vec<KeptStep>,
}

use_case! {
    /// The steps of a file, for a view that goes on with it.
    GetChangedFile
}

impl GetChangedFile {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        id: &ChangedFileId,
    ) -> Result<ChangedFileContent, DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Read)
            .await?;
        let files = &deps.changed_files;
        // What is known of the file and its steps are of one moment.
        let _lock = files.lock(id).await;
        let file = files.owned(&identity.id, id).await?;
        // When all of it is saved the record is gone, and the next look says so.
        files.settled_or_stored(file).await;
        let file = files.owned(&identity.id, id).await?;
        let steps = files.text_kept(id).await?.steps;
        Ok(ChangedFileContent { file, steps })
    }
}

use_case! {
    /// The bytes that the steps of a file begin from.
    ReadChangedOriginal
}

impl ReadChangedOriginal {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        id: &ChangedFileId,
    ) -> Result<(KeptOriginal, Vec<u8>), DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Read)
            .await?;
        let files = &deps.changed_files;
        let _lock = files.lock(id).await;
        let file = files.owned(&identity.id, id).await?;
        let text = files.text_kept(id).await?;
        Ok((file.original, text.original))
    }
}

use_case! {
    /// Lets a view go on with the file. The view that had it until now is refused from here on.
    ClaimChangedFile
}

impl ClaimChangedFile {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        id: &ChangedFileId,
        view: String,
    ) -> Result<ChangedFile, DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Write)
            .await?;
        let files = &deps.changed_files;
        let _lock = files.lock(id).await;
        let file = files.owned(&identity.id, id).await?;
        files.settled(file).await?;
        let file = files.owned(&identity.id, id).await?;
        let claimed = ChangedFile {
            claim: ChangedFileClaim {
                id: deps.ids.next(),
                view,
            },
            used_at: deps.clock.now(),
            ..file
        };
        files.store().update(&claimed, &[]).await?;
        files.publish(claimed.clone());
        Ok(claimed)
    }
}

use_case! {
    /// Forgets the changes of a file. A view names its claim; the list of all changes needs none. With `last_step` only when nothing
    /// was typed after it.
    DiscardChangedFile
}

impl DiscardChangedFile {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        id: &ChangedFileId,
        claim: Option<&str>,
        last_step: Option<u64>,
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Write)
            .await?;
        let files = &deps.changed_files;
        let _lock = files.lock(id).await;
        let owner = &identity.id;
        let file = match claim {
            Some(claim) => files.claimed(owner, id, claim).await?,
            None => files.owned(owner, id).await?,
        };
        if last_step.is_some_and(|last| last != file.last_step) {
            let message = "Another view went on with this file";
            return Err(conflict("claimed", message, []));
        }
        let Some(file) = files.settled(file).await? else {
            return Ok(());
        };
        deps.end_pending_plan(&file).await?;
        files.store().remove(id).await?;
        files.publish_end(file, ChangedFileEnd::Discarded);
        Ok(())
    }
}

impl UseCaseDeps {
    /// Takes back a save whose plan nobody confirmed yet. One whose job may still write the file is refused: what it writes is of
    /// the changes as they are.
    pub(super) async fn end_pending_plan(&self, file: &ChangedFile) -> Result<(), DomainError> {
        let Some(save) = &file.saving else {
            return Ok(());
        };
        let _lock = self
            .plan_locks
            .lock(&PlanId::parse(save.id.as_str())?)
            .await;
        match self.changed_files.state_of(file, save).await? {
            SaveState::Running(_) => Err(conflict("saving", "The file is just being saved", [])),
            SaveState::Planned(plan) => {
                self.plans.delete(&plan, &file.owner_id).await;
                Ok(())
            }
            SaveState::Over(_) => Ok(()),
        }
    }
}
