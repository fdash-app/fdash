//! A file that a screen has open: it reads it and hears what becomes of it.
use std::any::Any;
use std::rc::Rc;

use super::context::Cx;
use super::error::{Result, overtaken};
use super::file::{FilePath, display};
use super::host::Bytes;
use super::session::{Open, SharedCell, drawn_after, stop_listening};
use super::work::Handled;
use crate::edits::FileReader;
use crate::text::TextSource;
use crate::types::{ErrorCode, PathSegment, PluginError};
use crate::{TextEncoding, failure};

/// A file opened with [`cx.open_file`](Cx::open_file). `size`, `modified_at` and `problem` say what fdash told last: how it was when it
/// was opened, and with a listener how it is now. `read` and `stream` always read the file as it is then.
///
/// A clone is the same opened file. Dropping it does not close it: its listeners go on until [`close`](Self::close) or the end of the
/// screen.
#[derive(Clone)]
pub struct OpenScreenFile {
    pub(super) open: Rc<Open>,
    shared: SharedCell,
}

impl OpenScreenFile {
    pub(crate) async fn at(shared: &SharedCell, path: &FilePath) -> Result<Self> {
        let answer = shared.borrow().host.stat(path.clone().into());
        let entry = drawn_after(shared, answer).await?;
        let open = Open::new(&mut shared.borrow_mut().open_files, path, &entry);
        Ok(Self::of(shared, open))
    }

    pub(crate) fn of(shared: &SharedCell, open: Rc<Open>) -> Self {
        Self {
            open,
            shared: Rc::clone(shared),
        }
    }

    pub fn path(&self) -> &FilePath {
        &self.open.path
    }

    /// The name as text, which a name that is no valid UTF-8 has too.
    pub fn display_name(&self) -> String {
        display(&self.open.name)
    }

    pub fn name(&self) -> &PathSegment {
        &self.open.name
    }

    /// `None` when it is not known, which is not the same as an empty file.
    pub fn size(&self) -> Option<u64> {
        self.open.now.borrow().size
    }

    /// Milliseconds since 1970.
    pub fn modified_at(&self) -> Option<i64> {
        self.open.now.borrow().modified_at
    }

    /// Why the file cannot be read now, such as the code `NotFound`; it ends by itself when the file is back.
    pub fn problem(&self) -> Option<PluginError> {
        self.open.now.borrow().problem.clone()
    }

    /// The bytes from `offset` one after another, at most `length` (all). For a whole file, however large.
    pub async fn stream(
        &self,
        offset: u64,
        length: Option<u64>,
    ) -> Result<FileStream, PluginError> {
        self.check()?;
        let path = self.open.path.clone().into();
        let host = self.shared.borrow().host.clone();
        let bytes = host.read_file(path, offset, length).await?;
        self.check()?;
        Ok(FileStream {
            file: self.clone(),
            bytes,
        })
    }

    /// Up to `length` bytes from `offset`; fewer only at the end of the file. For parts that fit into memory.
    pub async fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>, PluginError> {
        let stream = self.stream(offset, Some(length)).await?;
        let read = stream.bytes.collect(length).await?;
        self.check()?;
        Ok(read)
    }

    /// Something about the file changed: it grew, another took its place, it vanished or came back. fdash looks about once a second while
    /// the user sees the screen; what changed meanwhile is told once, when they see it again. It fails for a closed file, and for the 33rd
    /// file at once.
    pub fn on_change<S: 'static, R: Handled<S>>(
        &self,
        _cx: &Cx<S>,
        listener: impl Fn(&mut S) -> R + 'static,
    ) -> Result {
        self.check()?;
        let listener = move |state: &mut dyn Any| {
            super::erased::typed(state, |state| listener(state).into_work().0)
        };
        super::session::listen(&self.shared, &self.open, Rc::new(listener))
    }

    /// Ends its listeners and its reads. Closing the screen does it too.
    pub fn close(&self) {
        self.open.is_closed.set(true);
        stop_listening(&self.shared, &self.open);
    }

    /// Whether reading it fails by now.
    #[cfg(test)]
    pub(crate) fn read_is_over(&self) -> bool {
        self.open.is_closed.get()
    }

    fn check(&self) -> Result<(), PluginError> {
        match self.open.is_closed.get() {
            true if self.open.is_overtaken.get() => Err(overtaken("The file is closed")),
            true => Err(failure(ErrorCode::Cancelled, "The file is closed")),
            false => Ok(()),
        }
    }
}

impl FileReader for OpenScreenFile {
    fn size(&self) -> Option<u64> {
        self.size()
    }

    async fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>, PluginError> {
        self.read(offset, length).await
    }
}

impl TextSource for OpenScreenFile {
    type Pieces = FileStream;

    async fn text(
        &self,
        chosen: Option<TextEncoding>,
    ) -> Result<(TextEncoding, FileStream), PluginError> {
        self.check()?;
        let path = self.open.path.clone().into();
        let host = self.shared.borrow().host.clone();
        let (encoding, bytes) = host.read_text(path, chosen).await?;
        self.check()?;
        let file = self.clone();
        Ok((encoding, FileStream { file, bytes }))
    }

    async fn next(pieces: &mut FileStream) -> Result<Option<Vec<u8>>, PluginError> {
        pieces.next().await
    }
}

/// The bytes of a file of a screen. Dropped before its end, it is cancelled.
pub struct FileStream {
    file: OpenScreenFile,
    bytes: Bytes,
}

impl FileStream {
    /// The next bytes, never empty and at most 1 MiB; `None` at the end.
    pub async fn next(&mut self) -> Result<Option<Vec<u8>>, PluginError> {
        self.file.check()?;
        let piece = self.bytes.next().await?;
        self.file.check()?;
        Ok(piece)
    }
}
