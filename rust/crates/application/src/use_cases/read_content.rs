//! Reads a file or a part of it.

use std::fmt;
use std::sync::Arc;

use fdash_domain::{
    DomainError, DomainErrorCode, Entry, EntryKind, EntryName, UserIdentity, VfsPath,
};

use super::UseCaseDeps;
use crate::file_looks::FileLooks;
use crate::ports::{AccessAction, ByteSource, ReadOptions, VfsProvider};

/// Inclusive start, exclusive end; both inside the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentRange {
    pub start: u64,
    pub end: u64,
}

/// Which part of a file of the given size is wanted; `None` is the whole file. An error ends the
/// request before the file is opened, so the transport can answer 416.
pub type ChooseRange<'a> =
    &'a (dyn Fn(u64) -> Result<Option<ContentRange>, DomainError> + Send + Sync);

pub struct FileContent {
    /// The file itself; for a symlink, the file it points to.
    pub entry: Entry,
    /// The size of the file that was opened, also in `entry`; the end of the bytes when they go to the end it had when it
    /// was looked at, as it may have grown since.
    pub size: u64,
    /// The name the user asked for: the link's own name when the path is a symlink.
    pub requested_name: EntryName,
    /// The bytes of `range`, or of the whole file.
    pub data: ByteSource,
    pub range: Option<ContentRange>,
}

impl fmt::Debug for FileContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut fields = formatter.debug_struct("FileContent");
        fields.field("entry", &self.entry).field("size", &self.size);
        fields.field("range", &self.range).finish_non_exhaustive()
    }
}

use_case! {
    /// Content of a file for download or a viewer, whole or one byte range. The range is checked
    /// against the size first, so the transport can answer 416 without opening the file. A symlink is
    /// followed wherever it leads. Read for a plugin, the plugin has to be allowed to read files too.
    ReadContent
}

impl ReadContent {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        path: &VfsPath,
        plugin_id: Option<&str>,
        range: ChooseRange<'_>,
    ) -> Result<FileContent, DomainError> {
        if let Some(plugin_id) = plugin_id {
            self.deps.check_reads_for(identity, plugin_id).await?;
        }
        let ReadableFile {
            provider,
            mut entry,
            mut size,
        } = self.deps.readable_file(identity, path).await?;
        let name = path.name().ok_or_else(|| not_a_file(path))?;
        let wanted = range(size)?;
        // Always bounded by the size announced to the client: a file growing during the download must
        // not send more bytes than Content-Length says (M1-01).
        let ContentRange { start, end } = wanted.unwrap_or(ContentRange {
            start: 0,
            end: size,
        });
        let options = ReadOptions::between(start, end);
        let content = provider.read(&entry.path, options).await?;
        // The file may have changed since it was looked at: what is told of it is of the bytes that are sent.
        if let Some(opened) = content.opened {
            if opened.size < end {
                let message = "The file was changed while it was opened";
                return Err(refused(DomainErrorCode::IoError, message, path));
            }
            entry.mtime_ms = opened.mtime_ms;
            // Bytes to the end it had stay the end: who is told of more takes them for too few.
            if end < size {
                size = opened.size;
                entry.size = Some(size);
            }
        }
        Ok(FileContent {
            entry,
            size,
            requested_name: name.clone(),
            data: content.data,
            range: wanted,
        })
    }
}

/// A file somebody may read.
pub(super) struct ReadableFile {
    pub(super) provider: Arc<dyn VfsProvider>,
    /// The file itself; for a symlink, the file it points to.
    pub(super) entry: Entry,
    pub(super) size: u64,
}

impl UseCaseDeps {
    /// The file at `path`, a link followed to what it leads to.
    pub(super) async fn readable_file(
        &self,
        identity: &UserIdentity,
        path: &VfsPath,
    ) -> Result<ReadableFile, DomainError> {
        let (provider, entry) = self.followed_file(identity, path, None).await?;
        let size = entry.size.ok_or_else(|| not_a_file(path))?;
        Ok(ReadableFile {
            provider,
            entry,
            size,
        })
    }

    /// As [`Self::readable_file`], also one of which the size is not known. `looks`: an answer to `stat` of at most that
    /// age will do.
    pub(super) async fn followed_file(
        &self,
        identity: &UserIdentity,
        path: &VfsPath,
        looks: Option<(&FileLooks, i64)>,
    ) -> Result<(Arc<dyn VfsProvider>, Entry), DomainError> {
        let mut provider = self.readable_provider(identity, path).await?;
        let mut entry = stat(&*provider, path, looks).await?;
        if entry.kind == EntryKind::Symlink {
            // The file is named by where it is in the storage, and else read through the link.
            let target = entry.symlink.as_ref().and_then(|link| link.target.clone());
            let mut found = None;
            if let Some(target) = target {
                // The target is read too, so the user must be allowed to read it (M1-11).
                self.check_path(identity, AccessAction::Read, &target)
                    .await?;
                let beyond = self.readable_provider(identity, &target).await?;
                let named = stat(&*beyond, &target, looks).await?;
                if named.kind == EntryKind::File {
                    found = Some((beyond, named));
                }
            }
            (provider, entry) = if let Some(found) = found {
                found
            } else {
                let entry = provider.stat_followed(path).await?;
                (provider, entry)
            };
        }
        match entry.kind {
            EntryKind::File => Ok((provider, entry)),
            _ => Err(not_a_file(path)),
        }
    }
}

async fn stat(
    provider: &dyn VfsProvider,
    path: &VfsPath,
    looks: Option<(&FileLooks, i64)>,
) -> Result<Entry, DomainError> {
    match looks {
        Some((looks, max_age_ms)) => looks.stat(provider, path, max_age_ms).await,
        None => provider.stat(path).await,
    }
}

fn not_a_file(path: &VfsPath) -> DomainError {
    refused(DomainErrorCode::ValidationError, "Not a file", path)
}

fn refused(code: DomainErrorCode, message: &str, path: &VfsPath) -> DomainError {
    DomainError::new(code, message).with_details([("path", path.to_string().into())])
}
