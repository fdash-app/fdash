//! An opened file: the one way to read bytes, in tasks, operations, archives and renditions.

use crate::bindings::host::fdash::plugin::files::{FileRef, TextEncoding, read_file, read_text};
use crate::edits::FileReader;
use crate::renditions::RenditionRequest;
use crate::text::TextSource;
use crate::types::{Entry, EntryKind, ErrorCode, PathSegment, PluginError, VfsPath};
use crate::vfs::MountRequest;
use crate::{Incoming, failure};

pub(crate) fn refuse_folder(entry: &Entry) -> Result<(), PluginError> {
    if entry.kind == EntryKind::Directory {
        let message = "Only a file can be opened";
        return Err(failure(ErrorCode::InvalidInput, message));
    }
    Ok(())
}

/// A file that a call reads. Opening asks fdash nothing.
#[derive(Debug, Clone)]
pub struct OpenFile {
    call: u32,
    file: FileRef,
    name: PathSegment,
    size: Option<u64>,
}

impl OpenFile {
    /// The file at `path` in a task, an operation or an open screen, of which `files::stat` or a listing told `entry`. An archive may
    /// not tell the size of a file in it: `size` is `None` then, and `stream` gives all its bytes.
    pub fn at(call: u32, path: VfsPath, entry: &Entry) -> Result<Self, PluginError> {
        refuse_folder(entry)?;
        Ok(Self {
            call,
            file: FileRef::Path(path),
            name: entry.name.clone(),
            size: entry.size,
        })
    }

    /// The file that a provider opens as a folder. It is there until the mount closes, for each call through
    /// [`OpenFile::for_call`].
    pub fn of_mount(call: u32, request: &MountRequest) -> Self {
        Self {
            call,
            file: FileRef::Given(request.mount),
            name: request.source_name.clone(),
            size: Some(request.source_size),
        }
    }

    /// The file that a rendition is made of. It is there while the call runs.
    pub fn of_rendition(call: u32, request: &RenditionRequest) -> Self {
        Self {
            call,
            file: FileRef::Given(request.source),
            name: request.source_name.clone(),
            size: Some(request.source_size),
        }
    }

    /// The same file, read by another call.
    pub fn for_call(&self, call: u32) -> Self {
        Self {
            call,
            ..self.clone()
        }
    }

    pub fn name(&self) -> &PathSegment {
        &self.name
    }

    /// `None` when it is not known, which is not the same as an empty file.
    pub fn size(&self) -> Option<u64> {
        self.size
    }

    /// The bytes from `offset` one after another, at most `length` (all). For a whole file, however large.
    pub async fn stream(&self, offset: u64, length: Option<u64>) -> Result<Incoming, PluginError> {
        let stream = read_file(self.call, self.file.clone(), Some(offset), length).await?;
        Ok(Incoming::new(stream))
    }

    /// Up to `length` bytes from `offset`; fewer only at the end of the file. For parts that fit into memory.
    pub async fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>, PluginError> {
        self.stream(offset, Some(length))
            .await?
            .collect(length)
            .await
    }
}

impl FileReader for OpenFile {
    fn size(&self) -> Option<u64> {
        self.size
    }

    async fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>, PluginError> {
        self.read(offset, length).await
    }
}

impl TextSource for OpenFile {
    type Pieces = Incoming;

    async fn text(
        &self,
        chosen: Option<TextEncoding>,
    ) -> Result<(TextEncoding, Incoming), PluginError> {
        let text = read_text(self.call, self.file.clone(), chosen).await?;
        Ok((text.encoding, Incoming::new(text.utf8)))
    }

    async fn next(pieces: &mut Incoming) -> Result<Option<Vec<u8>>, PluginError> {
        pieces.next().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_without_a_size_opens_and_a_folder_does_not() {
        let opened = |kind, size| {
            let name = PathSegment::Text("a".to_owned());
            let path = VfsPath {
                root_id: "media".to_owned(),
                mounts: Vec::new(),
                segments: vec![name.clone()],
            };
            let entry = Entry {
                name,
                kind,
                size,
                mtime_ms: None,
                child_count: None,
                writable: None,
            };
            OpenFile::at(1, path, &entry).map(|file| file.size())
        };
        assert_eq!(opened(EntryKind::File, Some(5)).expect("a file"), Some(5));
        assert_eq!(opened(EntryKind::File, None).expect("a file"), None);
        let refused = opened(EntryKind::Directory, None).expect_err("a folder");
        assert_eq!(refused.code, ErrorCode::InvalidInput);
    }
}
