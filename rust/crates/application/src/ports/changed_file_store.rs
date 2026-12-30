//! Port: stores the changed files that fdash keeps until they are saved (ADR-0061).

use std::fmt;

use async_trait::async_trait;
use fdash_domain::{ChangedFileId, DomainError, JobId, UserId, VfsPath};
use fdash_encodings::TextEncoding;
use fdash_file_changes::Step;

/// What is known of a changed file without its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub id: ChangedFileId,
    pub owner_id: UserId,
    /// The file itself, also when it was opened through a link. One user has one record of a path at most.
    pub path: VfsPath,
    /// The plugin whose editor began.
    pub plugin_id: String,
    /// That of the original.
    pub encoding: Option<TextEncoding>,
    pub original: KeptOriginal,
    /// The number of the last step, that of the original when there is none.
    pub last_step: u64,
    /// The length of the text with all steps.
    pub size: u64,
    /// What the steps take, by which their number is limited.
    pub steps_bytes: u64,
    pub claim: ChangedFileClaim,
    pub started_at: i64,
    /// When the last step came.
    pub changed_at: i64,
    /// When a view showed it last, or a step came.
    pub used_at: i64,
    /// A save that has not ended.
    pub saving: Option<PendingSave>,
    /// The step up to which a save was last tried. Its job may still have written the file after everybody took it for lost:
    /// a file with that text is saved, not changed by somebody else.
    pub tried: Option<u64>,
}

impl ChangedFile {
    /// Whether nobody used it since `used_before` and no save holds it.
    pub fn is_unused(&self, used_before: i64) -> bool {
        self.used_at < used_before && self.saving.is_none()
    }
}

/// The bytes that the steps begin from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptOriginal {
    pub sha256: [u8; 32],
    pub size: u64,
    /// The number of the last step that is in it; 0 when none is.
    pub step: u64,
}

/// The one view that may change the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFileClaim {
    /// What a request has to name. Each claim gets a new one.
    pub id: String,
    pub view: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSave {
    /// The id of the job, and of the plan before it.
    pub id: JobId,
    /// The last step that it saves.
    pub up_to: u64,
}

/// A step with the encoding of the text from it on, when that is another one than before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptStep {
    pub step: Step,
    pub encoding: Option<TextEncoding>,
}

/// One that leaves the encoding as it is.
impl From<Step> for KeptStep {
    fn from(step: Step) -> Self {
        Self {
            step,
            encoding: None,
        }
    }
}

/// The original and the steps since: the user's text.
#[derive(Clone, PartialEq, Eq)]
pub struct KeptText {
    pub original: Vec<u8>,
    pub steps: Vec<KeptStep>,
}

/// Only sizes: contents are never logged.
impl fmt::Debug for KeptText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (original, steps) = (self.original.len(), self.steps.len());
        write!(formatter, "KeptText({original} bytes, {steps} steps)")
    }
}

/// Durable storage of changed files. Only the server process holds an implementation (single writer).
///
/// Promises: every method is one transaction, so a crash leaves all of it or none; what a method stored is on the disk when it
/// returns, except `touch`. A full disk is `NO_SPACE`, other failures of the store are `IO_ERROR`; both change nothing. No error
/// says anything of the text. Whose a record is, is checked by the caller.
#[async_trait]
pub trait ChangedFileStore: fmt::Debug + Send + Sync {
    /// Those of a user, the last one changed first.
    async fn list(&self, owner: &UserId) -> Result<Vec<ChangedFile>, DomainError>;

    async fn find(&self, id: &ChangedFileId) -> Result<Option<ChangedFile>, DomainError>;

    async fn at_path(
        &self,
        owner: &UserId,
        path: &VfsPath,
    ) -> Result<Option<ChangedFile>, DomainError>;

    /// Those with a save that has not ended, of every user.
    async fn saving(&self) -> Result<Vec<ChangedFile>, DomainError>;

    async fn text(&self, id: &ChangedFileId) -> Result<Option<KeptText>, DomainError>;

    /// Stores a new one, in the place of `replaces` when that is given. Whether it did: not when the user has another record
    /// of the path.
    async fn create(
        &self,
        file: &ChangedFile,
        text: &KeptText,
        replaces: Option<&ChangedFileId>,
    ) -> Result<bool, DomainError>;

    /// Stores what is known of the file now, with steps after those there are. One that is not there any more is `NOT_FOUND`, here and
    /// in `rebase`: it never comes back without its text.
    async fn update(&self, file: &ChangedFile, more: &[KeptStep]) -> Result<(), DomainError>;

    /// Stores what is known of the file after a save: the new original, without the steps that are in it.
    async fn rebase(&self, file: &ChangedFile, original: &[u8]) -> Result<(), DomainError>;

    /// Forgetting one that is not there is no error.
    async fn remove(&self, id: &ChangedFileId) -> Result<(), DomainError>;

    /// Notes that views of the user show these now.
    async fn touch(
        &self,
        owner: &UserId,
        ids: &[ChangedFileId],
        now: i64,
    ) -> Result<(), DomainError>;

    /// Those that are unused since `used_before`, of every user.
    async fn unused(&self, used_before: i64) -> Result<Vec<ChangedFile>, DomainError>;
}
