//! What is in the user's file now.

use std::fmt::Write as _;

use fdash_domain::{DomainError, DomainErrorCode, EntryKind, VfsPath};
use futures_util::StreamExt as _;

use super::MAX_CHANGED_TEXT_BYTES;
use crate::mounts::RootResolver;
use crate::ports::{ByteRange, ReadOptions, VfsProvider};

/// The file as it was found.
pub(crate) enum Look {
    File {
        bytes: Vec<u8>,
        mtime_ms: i64,
    },
    /// Larger than any text that is kept.
    TooLarge,
    Gone,
    /// A link or a folder has its name.
    Other,
}

/// Looks at the file, all of it: its size and time do not tell for certain that nobody changed it.
pub(crate) async fn look_at(resolver: &RootResolver, path: &VfsPath) -> Result<Look, DomainError> {
    let look = async {
        let provider = resolver.provider(path).await?;
        let entry = provider.stat(path).await?;
        if entry.kind != EntryKind::File {
            return Ok::<_, DomainError>(Look::Other);
        }
        let size = entry.size;
        if size.is_some_and(|size| size > MAX_CHANGED_TEXT_BYTES) {
            return Ok(Look::TooLarge);
        }
        let read = bytes_of(&*provider, path, MAX_CHANGED_TEXT_BYTES).await?;
        Ok(match read {
            Some((bytes, opened)) => Look::File {
                bytes,
                mtime_ms: opened.unwrap_or(entry.mtime_ms),
            },
            None => Look::TooLarge,
        })
    };
    match look.await {
        Err(error)
            if matches!(
                error.code,
                DomainErrorCode::NotFound | DomainErrorCode::NotADirectory
            ) =>
        {
            Ok(Look::Gone)
        }
        look => look,
    }
}

/// The bytes of a file and the time it had when it was opened, where that is known; `None` when there are more than `most`.
pub(crate) async fn bytes_of(
    provider: &dyn VfsProvider,
    path: &VfsPath,
    most: u64,
) -> Result<Option<(Vec<u8>, Option<i64>)>, DomainError> {
    let options = ReadOptions {
        range: Some(ByteRange {
            start: 0,
            end: Some(most + 1),
        }),
        at_most: true,
        now: true,
    };
    let mut content = provider.read(path, options).await?;
    let mut bytes = Vec::new();
    while let Some(part) = content.data.next().await {
        bytes.extend_from_slice(&part?);
    }
    let is_larger = u64::try_from(bytes.len()).is_ok_and(|length| length > most);
    let opened = content.opened.map(|opened| opened.mtime_ms);
    Ok((!is_larger).then_some((bytes, opened)))
}

/// A digest as text.
pub(crate) fn hex_of(digest: &[u8; 32]) -> String {
    digest.iter().fold(String::new(), |mut text, byte| {
        // Writing into a text cannot fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}
