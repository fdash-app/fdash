//! Looks at what is there now. Nothing is looked at twice, and nothing the user may not read.

use std::collections::HashMap;

use fdash_application::list_all_entries;
use fdash_application::ports::{AccessAction, ListOptions, VfsProvider};
use fdash_application::use_cases::UseCaseDeps;
use fdash_domain::{
    DomainError, DomainErrorCode, Entry, EntryKind, ItemMark, JobId, Operation, RootKey,
    UserIdentity, VfsPath, aside_of,
};
use futures_util::stream::{StreamExt as _, iter};

use super::left_out::Reason;
use super::names::Names;

/// Items looked at together, as for every plan.
const AT_ONCE: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Seen {
    Nothing,
    Item(Box<Entry>),
    /// The disk does not say.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Root {
    Gone,
    ReadOnly,
    Writable,
}

#[derive(Debug)]
pub(super) struct Looker<'a> {
    deps: &'a UseCaseDeps,
    identity: &'a UserIdentity,
    seen: HashMap<VfsPath, Seen>,
    roots: HashMap<RootKey, Root>,
    /// Folders that were walked, and why each stays.
    walked: HashMap<(VfsPath, i64), Option<Reason>>,
    /// What the job itself changed after it had moved a folder.
    own: HashMap<VfsPath, ItemMark>,
    /// By folder: files that an undo of the job was removing and left under another name, after their own.
    asides: HashMap<VfsPath, Vec<(VfsPath, VfsPath)>>,
    left_to_walk: usize,
    /// There was more to walk.
    stopped_early: bool,
}

/// `None` is a refusal of the disk, which only tells nothing; one of the access policy ends the preview.
async fn look_at(
    deps: &UseCaseDeps,
    identity: &UserIdentity,
    path: &VfsPath,
) -> Result<Seen, DomainError> {
    deps.check_path(identity, AccessAction::Read, path).await?;
    let found = match deps.resolver.provider(path).await {
        Ok(provider) => provider.stat(path).await,
        Err(error) => Err(error),
    };
    Ok(match found {
        Ok(entry) => Seen::Item(Box::new(entry)),
        Err(error) => match error.code {
            DomainErrorCode::NotFound | DomainErrorCode::NotADirectory => Seen::Nothing,
            _ => Seen::Unknown,
        },
    })
}

impl<'a> Looker<'a> {
    pub(super) fn new(deps: &'a UseCaseDeps, identity: &'a UserIdentity, to_walk: usize) -> Self {
        Self {
            deps,
            identity,
            seen: HashMap::new(),
            roots: HashMap::new(),
            walked: HashMap::new(),
            own: HashMap::new(),
            asides: HashMap::new(),
            left_to_walk: to_walk,
            stopped_early: false,
        }
    }

    /// Looks at the roots of these paths and answers how each compares names.
    pub(super) async fn open_roots(
        &mut self,
        paths: impl Iterator<Item = &VfsPath>,
    ) -> Result<Names, DomainError> {
        let mut names = Names::default();
        for path in paths {
            if self.roots.contains_key(path.root_key()) {
                continue;
            }
            let root = self.deps.resolver.root(path).await;
            let state = match &root {
                Err(_) => Root::Gone,
                Ok(root) if root.capabilities.writable => Root::Writable,
                Ok(_) => Root::ReadOnly,
            };
            if let Ok(root) = root {
                let key = path.root_key().clone();
                names.add_root(key, root.capabilities.case_sensitive);
            }
            self.roots.insert(path.root_key().clone(), state);
        }
        Ok(names)
    }

    /// Why nothing can be changed in the root of `path`.
    pub(super) fn locked(&self, path: &VfsPath) -> Option<Reason> {
        match self.roots.get(path.root_key()) {
            Some(Root::Writable) => None,
            Some(Root::ReadOnly) => Some(Reason::RootReadOnly),
            Some(Root::Gone) | None => Some(Reason::RootGone),
        }
    }

    /// Looks at many items together; [`Self::look`] knows them then.
    pub(super) async fn look_ahead(
        &mut self,
        paths: impl IntoIterator<Item = VfsPath>,
    ) -> Result<(), DomainError> {
        let (deps, identity) = (self.deps, self.identity);
        let looks = paths.into_iter().map(|path| async move {
            let seen = look_at(deps, identity, &path).await;
            (path, seen)
        });
        let mut looks = iter(looks).buffer_unordered(AT_ONCE);
        while let Some((path, seen)) = looks.next().await {
            self.seen.insert(path, seen?);
        }
        Ok(())
    }

    pub(super) async fn look(&mut self, path: &VfsPath) -> Result<Seen, DomainError> {
        if let Some(seen) = self.seen.get(path) {
            return Ok(seen.clone());
        }
        let seen = look_at(self.deps, self.identity, path).await?;
        self.seen.insert(path.clone(), seen.clone());
        Ok(seen)
    }

    /// `None` when the folder cannot be read.
    pub(super) async fn list(&self, folder: &VfsPath) -> Result<Option<Vec<Entry>>, DomainError> {
        let (read, identity) = (AccessAction::Read, self.identity);
        self.deps.check_path(identity, read, folder).await?;
        let Ok(provider) = self.deps.resolver.provider(folder).await else {
            return Ok(None);
        };
        let provider: &dyn VfsProvider = &*provider;
        let options = ListOptions {
            child_counts: false,
            ..ListOptions::default()
        };
        Ok(list_all_entries(provider, folder, options).await.ok())
    }

    /// The file that an undo of the job `undone` was removing from `path` and left under its other name.
    pub(super) async fn set_aside(
        &mut self,
        undone: &JobId,
        path: &VfsPath,
    ) -> Result<Option<VfsPath>, DomainError> {
        let Some(folder) = path.parent() else {
            return Ok(None);
        };
        if !self.asides.contains_key(&folder) {
            let mut asides = Vec::new();
            for entry in self.list(&folder).await?.unwrap_or_default() {
                if let Some((id, index)) = entry.path.name().and_then(aside_of)
                    // A job that was cleared tells nothing.
                    && let Ok(undo) = self.deps.jobs.get(&id).await
                    && undo.undoes.as_ref() == Some(undone)
                    && let Some(plan) = &undo.plan
                    && let Some(Operation::Delete { path }) = plan.operations.get(index)
                {
                    asides.push((path.clone(), entry.path));
                }
            }
            self.asides.insert(folder.clone(), asides);
        }
        let asides = self.asides.get(&folder);
        let mut asides = asides.into_iter().flatten();
        let found = asides.find(|(removed, _)| removed == path);
        Ok(found.map(|(_, aside)| aside.clone()))
    }

    /// Not everything in the folders that go back whole was looked at.
    pub(super) fn stopped_early(&self) -> bool {
        self.stopped_early
    }

    /// The item is as the job left it, whenever that was.
    pub(super) fn is_own(&mut self, entry: &Entry) {
        self.own.insert(entry.path.clone(), ItemMark::of(entry));
    }

    /// The own changes later than `since`, for the worker, which knows none of these paths.
    pub(super) fn own_since(self, since: i64) -> Vec<ItemMark> {
        let mut own: Vec<_> = self.own.into_values().collect();
        own.retain(|mark| mark.mtime_ms > since);
        own.sort_by_key(|mark| mark.mtime_ms);
        own
    }

    /// `entry` may be of a listing, which does not tell which item it is.
    fn is_newer(&self, entry: &Entry, until: i64) -> bool {
        let own = self.own.get(&entry.path);
        let own = own.map(|own| (own.kind, own.size, own.mtime_ms));
        entry.mtime_ms > until && own != Some((entry.kind, entry.size, entry.mtime_ms))
    }

    /// Why a folder cannot go back whole: something in it changed after `until` by another hand.
    pub(super) async fn newer_in(
        &mut self,
        folder: &Entry,
        until: i64,
    ) -> Result<Option<Reason>, DomainError> {
        let key = (folder.path.clone(), until);
        if let Some(known) = self.walked.get(&key) {
            return Ok(*known);
        }
        let found = self.walk(folder, until).await?;
        self.walked.insert(key, found);
        Ok(found)
    }

    async fn walk(&mut self, folder: &Entry, until: i64) -> Result<Option<Reason>, DomainError> {
        if self.is_newer(folder, until) {
            return Ok(Some(Reason::FolderChanged));
        }
        let mut folders = vec![folder.path.clone()];
        while let Some(next) = folders.pop() {
            if self.left_to_walk == 0 {
                self.stopped_early = true;
                return Ok(None);
            }
            let Some(entries) = self.list(&next).await? else {
                return Ok(Some(Reason::Uncertain));
            };
            self.left_to_walk = self.left_to_walk.saturating_sub(entries.len().max(1));
            for entry in entries {
                if self.is_newer(&entry, until) {
                    return Ok(Some(Reason::FolderChanged));
                }
                if entry.kind == EntryKind::Directory {
                    folders.push(entry.path);
                }
            }
        }
        Ok(None)
    }
}
