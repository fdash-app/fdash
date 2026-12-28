//! How the bytes of a text file are read, for what fdash draws of it (ADR-0060).

use fdash_domain::{DomainError, DomainErrorCode, UserIdentity, VfsPath};
use fdash_encodings::{TextEncoding, encoding_of, telling_part};
use futures_util::TryStreamExt as _;
use tokio::sync::oneshot;

use crate::ports::ReadOptions;

use_case! {
    /// The encoding of a file whose bytes are not UTF-8, as the core reads it for plugins too. Read for a plugin, which has to be
    /// allowed to read files.
    FindFileEncoding
}

impl FindFileEncoding {
    /// `byte`: one of a large file that tells it; at most 2 MiB are read. One that is `chosen` holds and nothing is read.
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        plugin_id: &str,
        path: &VfsPath,
        byte: u64,
        chosen: Option<TextEncoding>,
    ) -> Result<TextEncoding, DomainError> {
        self.deps.check_reads_for(identity, plugin_id).await?;
        let file = self.deps.readable_file(identity, path).await?;
        if let Some(chosen) = chosen {
            return Ok(chosen);
        }
        let part = telling_part(file.size, byte.min(file.size));
        if part.is_empty() {
            return Ok(TextEncoding::Utf8);
        }
        let options = ReadOptions::between(part.start, part.end);
        let content = file.provider.read(&file.entry.path, options).await?;
        let mut bytes = Vec::new();
        let mut data = content.data;
        while let Some(piece) = data.try_next().await? {
            bytes.extend_from_slice(&piece);
        }
        let (tell, told) = oneshot::channel();
        // Up to 2 MiB are gone through.
        self.deps.tasks.spawn_blocking(Box::new(move || {
            // Who asked may have gone away.
            let _heard = tell.send(encoding_of(&bytes, file.size));
        }));
        told.await.map_err(|_| {
            let message = "The encoding of the file could not be found out";
            DomainError::new(DomainErrorCode::IoError, message)
        })
    }
}
