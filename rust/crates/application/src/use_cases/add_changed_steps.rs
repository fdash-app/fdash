//! More steps of a kept changed file.

use fdash_domain::{ChangedFileId, DomainError, UserIdentity};

use crate::changed_files::{ChangedFiles, conflict, with_steps};
use crate::ports::{AccessAction, ChangedFile, KeptStep};

/// What a view sends of what was typed.
#[derive(Debug, Clone)]
pub struct MoreSteps {
    pub claim: String,
    pub steps: Vec<KeptStep>,
}

use_case! {
    /// Adds steps, all of them or none, and answers the number of the last one that is kept. A view whose connection broke sends
    /// them again: those that are there are passed over.
    AddChangedSteps
}

impl AddChangedSteps {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        id: &ChangedFileId,
        more: MoreSteps,
    ) -> Result<u64, DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Write)
            .await?;
        let files = &deps.changed_files;
        let _lock = files.lock(id).await;
        let file = files.claimed(&identity.id, id, &more.claim).await?;
        let now = deps.clock.now();
        let file = add_steps(files, file, more.steps, now).await?;
        Ok(file.last_step)
    }
}

/// Stores the steps that are not there yet. The caller holds the lock of the file.
pub(super) async fn add_steps(
    files: &ChangedFiles,
    file: ChangedFile,
    steps: Vec<KeptStep>,
    now: i64,
) -> Result<ChangedFile, DomainError> {
    let last = file.last_step;
    let (known, new): (Vec<_>, Vec<_>) = steps.into_iter().partition(|it| it.step.number <= last);
    check_known(files, &file, &known).await?;
    if new.is_empty() {
        return Ok(file);
    }
    let file = with_steps(file, &new, now)?;
    files.store().update(&file, &new).await?;
    files.publish(file.clone());
    Ok(file)
}

/// A step that is sent again has to be the one that is kept: passing over another one would lose it silently. One that a save has
/// taken is not there to compare with.
async fn check_known(
    files: &ChangedFiles,
    file: &ChangedFile,
    known: &[KeptStep],
) -> Result<(), DomainError> {
    if known.iter().all(|it| it.step.number <= file.original.step) {
        return Ok(());
    }
    let kept = files.text_kept(&file.id).await?.steps;
    let differs = known.iter().any(|sent| {
        let same = kept.binary_search_by_key(&sent.step.number, |kept| kept.step.number);
        same.ok()
            .and_then(|at| kept.get(at))
            .is_some_and(|kept| kept != sent)
    });
    if differs {
        let message = "Another step with this number is kept already";
        return Err(conflict("stepDiffers", message, []));
    }
    Ok(())
}
