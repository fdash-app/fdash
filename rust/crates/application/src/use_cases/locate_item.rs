//! Where an item is on this machine, for the system's programs (desktop app, ADR-0062).

use std::sync::Arc;

use fdash_domain::{DomainError, DomainErrorCode, Entry, EntryKind, UserIdentity, VfsPath};
use futures_util::StreamExt as _;

use super::UseCaseDeps;
use crate::ports::{ItemLocator, ReadOptions, VfsProvider};

/// The first bytes of an ELF program, which an `AppImage` is too.
const PROGRAM_BEGINNING: &[u8] = b"\x7fELF";
/// The right to run, of the owner, the group or everyone.
const RUN_BITS: u32 = 0o111;

/// An item as the system can be asked about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocatedItem {
    /// The path of the item itself: a link stays a link, and the system follows it.
    pub os_path: String,
    /// A folder, or a link to one.
    pub is_folder: bool,
    /// A file with the right to run that is a program, not a script: the system starts it itself.
    pub may_run: bool,
}

/// Not one of [`super::UseCases`]: what the core API serves must not know a real path.
#[derive(Debug, Clone)]
pub struct LocateItem {
    deps: Arc<UseCaseDeps>,
    locator: Arc<dyn ItemLocator>,
}

impl LocateItem {
    pub fn new(deps: Arc<UseCaseDeps>, locator: Arc<dyn ItemLocator>) -> Self {
        Self { deps, locator }
    }

    /// Errors: `UNSUPPORTED` also for a link that leads out of its root or nowhere.
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        path: &VfsPath,
    ) -> Result<LocatedItem, DomainError> {
        if path.mount().is_some() {
            return Err(no_path(
                "An item in a mounted file has no path of the system",
            ));
        }
        let provider = self.deps.readable_provider(identity, path).await?;
        let entry = provider.stat(path).await?;
        let target = match &entry.symlink {
            None => None,
            Some(link) => {
                let target = link.target.as_ref();
                let target = target.ok_or_else(|| no_path("The link leads nowhere in its root"))?;
                Some(provider.stat(target).await?)
            }
        };
        let item = target.as_ref().unwrap_or(&entry);
        let is_folder = item.kind == EntryKind::Directory;
        if !is_folder && item.kind != EntryKind::File {
            return Err(no_path("Only files and folders are opened"));
        }
        Ok(LocatedItem {
            os_path: self.locator.os_path(path)?,
            is_folder,
            may_run: !is_folder && is_program(provider.as_ref(), item).await,
        })
    }
}

/// Only a filesystem with rights to run tells them; a file that cannot be read is no program.
async fn is_program(provider: &dyn VfsProvider, file: &Entry) -> bool {
    if file.mode.is_none_or(|mode| mode & RUN_BITS == 0) {
        return false;
    }
    let length = u64::try_from(PROGRAM_BEGINNING.len()).unwrap_or(u64::MAX);
    let options = ReadOptions {
        at_most: true,
        now: true,
        ..ReadOptions::between(0, length)
    };
    let Ok(opened) = provider.read(&file.path, options).await else {
        return false;
    };
    let mut content = opened.data;
    let mut beginning = Vec::new();
    while let Some(Ok(bytes)) = content.next().await {
        beginning.extend_from_slice(&bytes);
    }
    beginning.starts_with(PROGRAM_BEGINNING)
}

fn no_path(message: &str) -> DomainError {
    DomainError::new(DomainErrorCode::Unsupported, message)
}
