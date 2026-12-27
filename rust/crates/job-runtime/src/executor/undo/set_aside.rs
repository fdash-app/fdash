//! Removes a file under another name: whoever saves it in the last moment does that under its own name, which is free by
//! then or holds their file.

use fdash_application::ports::RenameOptions;
use fdash_domain::{
    DomainError, DomainErrorCode, Entry, EntryName, UndoGuard, VfsPath, aside_name, is_same_item,
};
use fdash_json::Json;

use super::Left;
use crate::executor::execution_state::ExecutionState;
use crate::executor::same_contents::{Comparison, compare_checksum};

const NO_REPLACE: RenameOptions = RenameOptions {
    overwrite: false,
    confine_to: None,
};

/// What became of a file that was set aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SetAside {
    Removed,
    /// It is not certainly what the job wrote, and has its own name again.
    Back(Left),
    /// The same, but its own name is taken.
    Kept,
}

/// `error` of the file at `aside` as one of the name the user knows.
fn as_of(error: DomainError, aside: &VfsPath, path: &VfsPath) -> DomainError {
    let (aside, path) = (aside.to_string(), path.to_string());
    let details = error.details.map(|details| {
        let named = details.iter().map(|(name, value)| {
            let is_aside = *value == Json::from(aside.as_str());
            let value = if is_aside {
                path.as_str().into()
            } else {
                value.clone()
            };
            (name.clone(), value)
        });
        named.collect()
    });
    DomainError {
        message: error.message.replace(&aside, &path),
        details,
        ..error
    }
}

impl ExecutionState<'_> {
    /// The name of operation `index` for the file it removes.
    pub(super) fn aside(&self, index: usize, path: &VfsPath) -> Option<VfsPath> {
        let name = aside_name(self.input.job_id, index);
        Some(path.parent()?.child(&EntryName::parse(&name).ok()?))
    }

    /// Why the file at `path` is not certainly the written one, with the very bytes.
    fn is_not_written(
        &self,
        path: &VfsPath,
        guard: &UndoGuard,
    ) -> Result<Option<Left>, DomainError> {
        let (Some(mark), Some(content)) = (&guard.mark, &guard.content) else {
            return Ok(Some(Left::Uncertain));
        };
        let item = self.stat(path)?;
        if !mark.is_same_renamed(&item) {
            return Ok(Some(Left::Changed));
        }
        Ok(match compare_checksum(self.input, &item, content)? {
            Comparison::Unreadable(_) => Some(Left::Unreadable),
            Comparison::Different => Some(Left::Changed),
            // It may have been saved while its bytes were read.
            Comparison::Same => (!is_same_item(&item, &self.stat(path)?)).then_some(Left::Changed),
        })
    }

    /// Removes the file `item` at `path`, looked at just now, by way of the name `aside`.
    pub(super) fn remove_by_way_of(
        &mut self,
        aside: &VfsPath,
        item: &Entry,
        guard: &UndoGuard,
    ) -> Result<Option<Left>, DomainError> {
        let path = &item.path;
        // Asked before too, so that a file of somebody else does not leave its name even for a moment.
        if let Some(left) = self.is_not_written(path, guard)? {
            return Ok(Some(left));
        }
        match self.provider(path)?.rename(path, aside, &NO_REPLACE) {
            Err(error) if error.code == DomainErrorCode::AlreadyExists => {
                return Ok(Some(Left::AsideTaken));
            }
            renamed => renamed?,
        }
        Ok(match self.end_aside(path, aside, guard)? {
            SetAside::Removed => None,
            SetAside::Back(left) => Some(left),
            SetAside::Kept => Some(Left::KeptAside),
        })
    }

    /// Removes the file at `aside` when it is the written one, and else gives it its name `path` back, if that is free. An
    /// error when it could not be removed; then too it has its name back, or a warning says where it is.
    pub(super) fn end_aside(
        &mut self,
        path: &VfsPath,
        aside: &VfsPath,
        guard: &UndoGuard,
    ) -> Result<SetAside, DomainError> {
        let provider = self.provider(path)?;
        let stays = match self.is_not_written(aside, guard) {
            Ok(None) => match provider.remove(aside, false) {
                Ok(()) => return Ok(SetAside::Removed),
                Err(error) => Err(error),
            },
            Ok(Some(left)) => Ok(left),
            Err(error) => Err(error),
        };
        match (stays, provider.rename(aside, path, &NO_REPLACE)) {
            (Ok(left), Ok(())) => Ok(SetAside::Back(left)),
            (Ok(_), Err(error)) if error.code == DomainErrorCode::AlreadyExists => {
                Ok(SetAside::Kept)
            }
            (Err(error), Ok(())) => Err(as_of(error, aside, path)),
            (Err(error), Err(_)) | (Ok(_), Err(error)) => {
                // The disk went away, or its permissions changed.
                let message = "It may still have this name, because it could be neither removed nor renamed back";
                self.warn(message, aside);
                Err(as_of(error, aside, path))
            }
        }
    }
}
