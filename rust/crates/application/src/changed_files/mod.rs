//! The changed files that fdash keeps until they are saved (ADR-0061, 1 and 2).

mod errors;
mod in_use;
mod look;
mod save_end;
mod steps;

use std::fmt;
use std::sync::Arc;

use fdash_domain::{ChangedFileId, DomainError, Job, JobId, PlanId, UserId};
use futures_util::FutureExt as _;
use tokio::sync::OwnedMutexGuard;

use self::in_use::InUse;
use crate::keyed_locks::KeyedLocks;
use crate::mounts::RootResolver;
use crate::ports::{
    ChangedFile, ChangedFileStore, Clock, EventPublisher, JobRepository, JobScheduler, KeptText,
    Logger, PlanStore, TaskSpawner, error_field,
};
use crate::{ChangedFileChange, ChangedFileEnd, CoreEvent};

pub use self::errors::missing;
pub(crate) use self::errors::{conflict, is_missing, too_large};
pub use self::in_use::ShownChangedFiles;
pub(crate) use self::look::{Look, bytes_of, hex_of, look_at};
pub(crate) use self::save_end::SaveState;
pub(crate) use self::steps::{text_after, with_steps};

/// The largest file of which changes are kept: `CHANGED_FILE_MAX_BYTES` of the contracts.
pub const MAX_CHANGED_FILE_BYTES: u64 = 256 * 1024;
/// The largest text that steps make of it: `CHANGED_TEXT_MAX_BYTES`. What a save made of a file may be as large.
pub const MAX_CHANGED_TEXT_BYTES: u64 = 512 * 1024;
/// The most that the steps of a file take: `CHANGED_STEPS_MAX_BYTES`.
pub const MAX_CHANGED_STEPS_BYTES: u64 = 4 * 1024 * 1024;
/// What a step takes besides its bytes: `CHANGED_STEP_EXTRA_BYTES`.
pub const CHANGED_STEP_EXTRA_BYTES: u64 = 64;

#[derive(Debug, Clone)]
pub struct ChangedFilesDeps {
    pub store: Arc<dyn ChangedFileStore>,
    pub jobs: Arc<dyn JobRepository>,
    pub scheduler: Arc<dyn JobScheduler>,
    pub plans: Arc<dyn PlanStore>,
    pub resolver: RootResolver,
    pub events: Arc<dyn EventPublisher>,
    pub clock: Arc<dyn Clock>,
    pub tasks: Arc<dyn TaskSpawner>,
    pub logger: Arc<dyn Logger>,
    /// Unsaved changes are removed this long after a view last showed them (`changes.keepDays`).
    pub keep_ms: i64,
}

/// The kept changed files. Whatever changes one holds its lock ([`ChangedFiles::lock`]), so steps, saves and the ends of their jobs
/// come one after the other. Copies share the locks.
#[derive(Debug, Clone)]
pub struct ChangedFiles(Arc<Shared>);

struct Shared {
    deps: ChangedFilesDeps,
    locks: KeyedLocks<ChangedFileId>,
    in_use: Arc<InUse>,
}

impl fmt::Debug for Shared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ChangedFiles")
    }
}

impl ChangedFiles {
    pub fn new(deps: ChangedFilesDeps) -> Self {
        Self(Arc::new(Shared {
            deps,
            locks: KeyedLocks::default(),
            in_use: Arc::default(),
        }))
    }

    pub(crate) fn store(&self) -> &dyn ChangedFileStore {
        &*self.0.deps.store
    }

    /// The right to change this one. Never waited for in a turn of the job coordinator, which its holder asks for jobs.
    pub(crate) async fn lock(&self, id: &ChangedFileId) -> OwnedMutexGuard<()> {
        self.0.locks.lock(id).await
    }

    /// The user's own; that of another one is not there either.
    pub(crate) async fn owned(
        &self,
        owner: &UserId,
        id: &ChangedFileId,
    ) -> Result<ChangedFile, DomainError> {
        let found = self.store().find(id).await?;
        let own = found.filter(|file| file.owner_id == *owner);
        own.ok_or_else(|| errors::missing(id))
    }

    /// [`Self::owned`], for the view that has the claim.
    pub(crate) async fn claimed(
        &self,
        owner: &UserId,
        id: &ChangedFileId,
        claim: &str,
    ) -> Result<ChangedFile, DomainError> {
        let file = self.owned(owner, id).await?;
        if file.claim.id == claim {
            return Ok(file);
        }
        Err(conflict(
            "claimed",
            "Another view goes on with this file",
            [],
        ))
    }

    /// The text of a file whose lock the caller holds. A record without one is never taken for an empty text.
    pub(crate) async fn text_kept(&self, id: &ChangedFileId) -> Result<KeptText, DomainError> {
        let text = self.store().text(id).await?;
        text.ok_or_else(|| errors::missing(id))
    }

    /// Tells the views of the user what is kept now.
    pub(crate) fn publish(&self, file: ChangedFile) {
        self.tell(ChangedFileChange {
            file,
            saved_up_to: None,
            not_saved: None,
            ended: None,
        });
    }

    pub(crate) fn publish_end(&self, file: ChangedFile, ended: ChangedFileEnd) {
        self.tell(ChangedFileChange {
            file,
            saved_up_to: None,
            not_saved: None,
            ended: Some(ended),
        });
    }

    fn tell(&self, change: ChangedFileChange) {
        let event = CoreEvent::ChangedFile(Box::new(change));
        self.0.deps.events.publish(event);
    }

    /// To be told of every job that has ended or was interrupted. It answers at once: the coordinator calls it in a turn.
    pub fn job_ended(&self, job: &Job) {
        self.end_save_of(job.id.clone());
    }

    /// To be told of a plan that waits for its confirmation no longer and has no job. It answers at once, as the caller may hold the
    /// lock of the plan, which a save asks for with that of the file.
    pub(crate) fn plan_gone(&self, plan: &PlanId) {
        // Both are the id of the save.
        if let Ok(id) = JobId::parse(plan.as_str()) {
            self.end_save_of(id);
        }
    }

    fn end_save_of(&self, id: JobId) {
        let files = self.clone();
        let end = async move { files.note_end_of(&id).await };
        self.0.deps.tasks.spawn(end.boxed());
    }

    async fn note_end_of(&self, id: &JobId) {
        let ended = async {
            let saving = self.store().saving().await?;
            let is_its = |file: &&ChangedFile| file.saving.as_ref().is_some_and(|it| it.id == *id);
            match saving.iter().find(is_its) {
                Some(file) => self.end_save(&file.id).await,
                None => Ok(()),
            }
        };
        if let Err(error) = ended.await {
            let fields = [
                ("jobId", id.as_str().into()),
                ("error", error_field(&error)),
            ];
            let message = "Cannot note the end of a save";
            self.0.deps.logger.error(message, fields);
        }
    }

    async fn end_save(&self, id: &ChangedFileId) -> Result<(), DomainError> {
        let _lock = self.lock(id).await;
        if let Some(file) = self.store().find(id).await? {
            self.settled(file).await?;
        }
        Ok(())
    }

    /// Finds out what became of the saves whose end nobody told: at the start, after the jobs were recovered, those that the core did
    /// not see to the end; later those whose plan is gone, and those whose end could not be noted.
    pub async fn end_lost_saves(&self) {
        let saving = self.store().saving().await.unwrap_or_else(|error| {
            self.log_lost(None, &error);
            Vec::new()
        });
        for file in saving {
            if let Err(error) = self.end_save(&file.id).await {
                self.log_lost(Some(&file.id), &error);
            }
        }
    }

    /// Removes those that no view shows and nobody came back to in time; answers how many. The composition root runs it from time
    /// to time, for the first time when clients could come back after the start and say what they show.
    pub async fn expire_unused(&self) -> usize {
        // One that nobody ended would hold its changes for ever.
        self.end_lost_saves().await;
        let expired = self.expire().await;
        expired.unwrap_or_else(|error| {
            let fields = [("error", error_field(&error))];
            let message = "Cannot expire unsaved changes";
            self.0.deps.logger.error(message, fields);
            0
        })
    }

    async fn expire(&self) -> Result<usize, DomainError> {
        let now = self.0.deps.clock.now();
        let used_before = now - self.0.deps.keep_ms;
        for (owner, ids) in self.0.in_use.shown() {
            self.store().touch(&owner, &ids, now).await?;
        }
        let mut count = 0;
        for old in self.store().unused(used_before).await? {
            count += usize::from(self.expire_one(&old.id, used_before).await?);
        }
        Ok(count)
    }

    /// Whether it went. A view may have come back to it since it was found.
    async fn expire_one(&self, id: &ChangedFileId, used_before: i64) -> Result<bool, DomainError> {
        let _lock = self.lock(id).await;
        let found = self.store().find(id).await?;
        let old = found.filter(|file| file.is_unused(used_before) && !self.0.in_use.has(file));
        let Some(old) = old else {
            return Ok(false);
        };
        self.store().remove(id).await?;
        self.publish_end(old, ChangedFileEnd::Expired);
        Ok(true)
    }

    /// Says which ones a client of the user shows, until what it returns is dropped.
    pub fn show(&self, owner: UserId, ids: Vec<ChangedFileId>) -> ShownChangedFiles {
        InUse::show(&self.0.in_use, owner, ids)
    }

    /// Those that the clients of the user show.
    pub(crate) fn in_use(&self, owner: &UserId) -> Vec<ChangedFileId> {
        let shown = self.0.in_use.shown().into_iter();
        let own = shown.filter(|(user, _)| user == owner);
        own.flat_map(|(_, ids)| ids).collect()
    }

    fn log_lost(&self, id: Option<&ChangedFileId>, error: &DomainError) {
        let id = id.map(|id| ("changedFileId", id.as_str().into()));
        let fields = id.into_iter().chain([("error", error_field(error))]);
        let message = "Cannot find out what became of a save";
        self.0
            .deps
            .logger
            .error(message, fields.collect::<Vec<_>>());
    }
}

#[cfg(test)]
mod tests {
    use fdash_domain::{DomainError, UserId};
    use fdash_encodings::TextEncoding;
    use futures_util::future::join;

    use crate::ports::Clock as _;
    use crate::ports::{ChangedFile, ChangedFileClaim, KeptOriginal, KeptText};
    use crate::testing::{FixedAccessPolicy, TestCore, others_go_on, test_path};

    use super::ChangedFileId;

    #[test]
    fn what_is_used_again_before_its_turn_does_not_expire() {
        let core = TestCore::new(FixedAccessPolicy::allow());
        let files = core.deps().changed_files;
        let id = ChangedFileId::parse("a").unwrap();
        let old = ChangedFile {
            id: id.clone(),
            owner_id: UserId::parse("owner").unwrap(),
            path: test_path("/media/docs/a.txt"),
            plugin_id: "editor".to_owned(),
            encoding: Some(TextEncoding::Utf8),
            original: KeptOriginal {
                sha256: [0; 32],
                size: 0,
                step: 0,
            },
            last_step: 0,
            size: 0,
            steps_bytes: 0,
            claim: ChangedFileClaim {
                id: "claim".to_owned(),
                view: "view".to_owned(),
            },
            started_at: 0,
            changed_at: 0,
            used_at: 0,
            saving: None,
            tried: None,
        };
        let text = KeptText {
            original: Vec::new(),
            steps: Vec::new(),
        };
        let store = files.store();
        core.run(store.create(&old, &text, None)).unwrap();
        let use_again = async {
            let _lock = files.lock(&id).await;
            others_go_on().await;
            let used = ChangedFile {
                used_at: core.clock.now(),
                ..old.clone()
            };
            store.update(&used, &[]).await
        };
        let (used, expired) = core.run(join(use_again, files.expire_unused()));
        assert_eq!((used, expired), (Ok::<_, DomainError>(()), 0));
        assert!(core.run(store.find(&id)).unwrap().is_some());
    }
}
