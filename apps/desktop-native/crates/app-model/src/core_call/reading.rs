//! The answers that come as a stream: a part of a file or a scan of it, a folder and a picture.

use super::listing_parts::FolderReading;
use super::{ContentHead, CoreCall, CoreFailure, CoreReply};
use crate::image::PictureBytes;
use crate::text::{ContentAnswer, Reading as TextReading, ScanProgress};

/// Content while it comes.
#[derive(Debug)]
pub(super) enum Reading {
    Text(TextReading),
    Folder(FolderReading),
    Picture(ContentHead, Vec<u8>),
}

impl Reading {
    pub fn of(call: &CoreCall, head: ContentHead) -> Self {
        match call {
            CoreCall::Range { from, to, .. } => Self::Text(TextReading::range(*from, *to, head)),
            CoreCall::Scan(ask) => Self::Text(TextReading::scan(&ask.question, head)),
            CoreCall::List { .. } => Self::Folder(FolderReading::new(head)),
            _ => Self::Picture(head, Vec::new()),
        }
    }

    pub fn take(&mut self, bytes: &[u8]) -> Option<ScanProgress> {
        match self {
            Self::Text(reading) => reading.take(bytes),
            Self::Folder(reading) => {
                reading.take(bytes);
                None
            }
            Self::Picture(_, picture) => {
                picture.extend_from_slice(bytes);
                None
            }
        }
    }

    pub fn end(self) -> Result<CoreReply, CoreFailure> {
        match self {
            Self::Text(reading) => Ok(match reading.end()? {
                ContentAnswer::Range(answer) => CoreReply::Range(answer),
                ContentAnswer::Scan(answer) => CoreReply::Scan(answer),
            }),
            Self::Folder(reading) => reading.end(),
            Self::Picture(head, picture) if head.status == 200 => {
                Ok(CoreReply::ImagePicture(PictureBytes(picture.into())))
            }
            Self::Picture(head, refused) => Err(head.refusal(&refused)),
        }
    }
}
