//! Reading one offered file as a stream that may be sought: it ends where the file ends, or it fails.

use std::sync::Arc;

use super::{OfferSource, OfferedContent, Unavailable};

pub struct FileReader {
    source: Arc<dyn OfferSource>,
    item: usize,
    size: Option<u64>,
    position: u64,
    /// What gives the bytes from `position` on.
    content: Option<Box<dyn OfferedContent>>,
}

impl std::fmt::Debug for FileReader {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileReader")
            .field("item", &self.item)
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

impl FileReader {
    pub fn new(source: Arc<dyn OfferSource>, item: usize, size: Option<u64>) -> Self {
        Self {
            source,
            item,
            size,
            position: 0,
            content: None,
        }
    }

    pub fn size(&self) -> Option<u64> {
        self.size
    }

    pub fn position(&self) -> u64 {
        self.position
    }

    /// Another reader of the same file at the same place.
    #[must_use]
    pub fn duplicate(&self) -> Self {
        Self {
            position: self.position,
            ..Self::new(Arc::clone(&self.source), self.item, self.size)
        }
    }

    /// The next read begins at `position`, which may be past the end.
    pub fn seek(&mut self, position: u64) {
        if position != self.position {
            self.position = position;
            self.content = None;
        }
    }

    /// Fills `buffer` as far as the file goes: less than all of it only at its end. A file of a known size
    /// that gives fewer or more bytes than that fails.
    pub fn read(
        &mut self,
        buffer: &mut [u8],
        idle: &mut dyn FnMut(),
    ) -> Result<usize, Unavailable> {
        let filled = self.fill(buffer, idle);
        if filled.is_err() {
            self.content = None;
        }
        filled
    }

    fn fill(&mut self, buffer: &mut [u8], idle: &mut dyn FnMut()) -> Result<usize, Unavailable> {
        let left = self.size.map(|size| size.saturating_sub(self.position));
        let wanted = left.map_or(buffer.len(), |left| {
            usize::try_from(left).map_or(buffer.len(), |left| left.min(buffer.len()))
        });
        let mut filled = 0;
        while filled < wanted {
            let target = buffer.get_mut(filled..wanted).ok_or(Unavailable)?;
            let most = target.len();
            let read = self.content()?.read(target, idle)?;
            if read > most || (read == 0 && self.size.is_some()) {
                return Err(Unavailable);
            }
            if read == 0 {
                break;
            }
            filled += read;
            self.position += read as u64;
        }
        // The last bytes are given only once the source has said that they are the last.
        if Some(self.position) == self.size && self.content.is_some() {
            if self.content()?.read(&mut [0], idle)? != 0 {
                return Err(Unavailable);
            }
            self.content = None;
        }
        Ok(filled)
    }

    fn content(&mut self) -> Result<&mut Box<dyn OfferedContent>, Unavailable> {
        let content = match self.content.take() {
            Some(content) => content,
            None => self.source.open(self.item, self.position)?,
        };
        Ok(self.content.insert(content))
    }
}
