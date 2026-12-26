//! What the job itself changed in a folder after it had moved that, so that it is not taken for the work of others.

use std::collections::HashMap;

use fdash_domain::{DomainError, EntryKind, ItemMark, VfsPath};

use super::planner::{Planner, Thing};
use super::records::OfOperation;

/// FAT keeps the times of folders in steps of two seconds, and Windows rounds them up.
pub(super) const FOLDER_TIME_STEP_MS: i64 = 2000;

impl Planner<'_> {
    /// Remembers what the operation left as it is today, where nobody changed it since. Asked before the operation is taken
    /// back, for those after a moved folder: only they can have changed something in it.
    pub(super) async fn note_own(&mut self, of: &OfOperation) -> Result<(), DomainError> {
        let mut folders: HashMap<VfsPath, i64> = HashMap::new();
        let mut touch = |folder: Option<VfsPath>, at: i64| {
            if let Some(folder) = folder {
                let last = folders.entry(folder).or_insert(at);
                *last = at.max(*last);
            }
        };
        let mut last = None;
        for (step, intent) in &of.done {
            // Without its time nothing tells what came later.
            let Some(ended_at) = step.ended_at else {
                continue;
            };
            last = last.max(Some(ended_at));
            for item in [&step.source, &step.target].into_iter().flatten() {
                touch(item.parent(), ended_at);
            }
            if let Some(target) = &step.target {
                touch(Some(target.clone()), ended_at);
                let known = [step.made.as_ref(), intent.as_ref().map(|it| &it.source)];
                self.note_file(target, known, ended_at).await?;
            }
        }
        if let Some(last) = last {
            for (folder, _) in &of.made {
                touch(folder.parent(), last);
                touch(Some(folder.clone()), last);
            }
            for folder in &of.removed {
                touch(folder.parent(), last);
            }
        }
        for (folder, at) in folders {
            let folder = self.stays.find(&folder);
            if let Thing::Item(entry) = self.thing_at(&folder).await?
                && entry.kind == EntryKind::Directory
                && entry.mtime_ms <= at.saturating_add(FOLDER_TIME_STEP_MS)
            {
                self.looker.is_own(&entry);
            }
        }
        Ok(())
    }

    async fn note_file(
        &mut self,
        path: &VfsPath,
        known: [Option<&ItemMark>; 2],
        ended_at: i64,
    ) -> Result<(), DomainError> {
        let path = self.stays.find(path);
        if let Thing::Item(entry) = self.thing_at(&path).await?
            && entry.kind != EntryKind::Directory
        {
            let mut known = known.into_iter().flatten().peekable();
            let is_unchanged = if known.peek().is_some() {
                known.any(|mark| mark.looks_like(&entry))
            } else {
                entry.mtime_ms <= ended_at
            };
            if is_unchanged {
                self.looker.is_own(&entry);
            }
        }
        Ok(())
    }
}
