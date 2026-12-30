//! How a core's paths are written for a person and read when one types them: in the text form of ADR-0004, or as
//! Windows writes them where the core runs on Windows. The API, addresses, storage and keys always carry the text
//! form; the web app writes the same two styles (`path-style.ts` of `web-core`), compared by `rust/vectors/path-styles.json`.

use crate::errors::DomainError;
use crate::ids::RootId;
use crate::path_style_windows::{read_windows, write_windows};
use crate::vfs_path::VfsPath;

/// The root that a drive letter leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveRoot {
    /// `A` to `Z`.
    pub letter: char,
    pub root_id: RootId,
}

/// The one style of a core, chosen where it is put together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PathStyle {
    #[default]
    TextForm,
    Windows(Vec<DriveRoot>),
}

impl PathStyle {
    /// What a typed text leads to; `None`: the roots overview.
    pub fn read(&self, typed: &str) -> Result<Option<VfsPath>, DomainError> {
        match self {
            Self::TextForm => read_text_form(typed.trim()),
            Self::Windows(drives) => read_windows(drives, typed),
        }
    }

    /// The text a person sees, edits and copies; [`PathStyle::read`] reads it back to the same path.
    pub fn write(&self, path: &VfsPath) -> String {
        match self {
            Self::TextForm => path.to_string(),
            Self::Windows(drives) => write_windows(drives, path),
        }
    }

    /// The drives that have a letter, where paths are written as Windows writes them.
    pub fn drives(&self) -> Option<&[DriveRoot]> {
        match self {
            Self::TextForm => None,
            Self::Windows(drives) => Some(drives),
        }
    }
}

/// The text form as a person types it: `/` is the roots overview and a trailing `/` is forgiven, but not the one of
/// a mount's root (`…zip:/`).
pub(crate) fn read_text_form(text: &str) -> Result<Option<VfsPath>, DomainError> {
    if text == "/" {
        return Ok(None);
    }
    let text = match text.strip_suffix('/') {
        Some(shorter) if !shorter.ends_with(':') => shorter,
        _ => text,
    };
    VfsPath::parse_text(text).map(Some)
}
