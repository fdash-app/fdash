//! A copy into the folder of its source gets a free name beside it: `a - Copy.txt` (owner decision 2027-01-01).

use std::collections::HashMap;

use fdash_domain::{
    DomainError, EntryName, Operation, Plan, UserIdentity, VfsPath, copy_names, loose_path_key,
    name_key, path_key,
};

use super::UseCaseDeps;
use crate::listing_pages::PageCursors;
use crate::ports::{ListOptions, VfsProvider};

impl UseCaseDeps {
    /// Gives every copy of `plan` that would land on its own source a name that is free in `target_dir`,
    /// so that the job shows it and a retry keeps it. The folder is read once. Everything else stays as
    /// it is and is refused as ever: a move, an item that is gone, a folder that cannot be written.
    pub(super) async fn copy_beside_sources(
        &self,
        identity: &UserIdentity,
        target_dir: &VfsPath,
        mut plan: Plan,
    ) -> Result<Plan, DomainError> {
        // A cheap look first: most plans copy from elsewhere and read nothing here.
        let loose = loose_path_key(target_dir);
        let may_be_here = |from: &VfsPath| {
            let parent = from.parent();
            parent.is_some_and(|parent| loose_path_key(&parent) == loose)
        };
        let is_candidate = |operation: &Operation| match operation {
            Operation::Copy { from, .. } => may_be_here(from),
            _ => false,
        };
        if !plan.operations.iter().any(is_candidate) {
            return Ok(plan);
        }
        let provider = self.readable_provider(identity, target_dir).await?;
        let capabilities = provider.capabilities();
        if !capabilities.writable {
            return Ok(plan);
        }
        let case_sensitive = capabilities.case_sensitive;
        let folder = path_key(target_dir, case_sensitive);
        let mut taken = names_in(&*provider, target_dir, case_sensitive).await?;
        for operation in &mut plan.operations {
            let Operation::Copy { from, to } = operation else {
                continue;
            };
            let parent = from.parent();
            let (Some(parent), Some(name)) = (parent, from.name()) else {
                continue;
            };
            if path_key(&parent, case_sensitive) != folder {
                continue;
            }
            let Some(&Some(is_directory)) = taken.get(&name_key(name, case_sensitive)) else {
                continue;
            };
            let free =
                |candidate: &EntryName| !taken.contains_key(&name_key(candidate, case_sensitive));
            if let Some(copy) = copy_names(name, is_directory).find(free) {
                *to = target_dir.child(&copy);
                // Taken from now on, by a name that is no source of this plan.
                taken.insert(name_key(&copy, case_sensitive), None);
            }
        }
        Ok(plan)
    }
}

/// Every name of `dir`, by the root's case rule: whether it is shown as a folder, `None` for a name that an
/// earlier copy of this plan gets.
async fn names_in(
    provider: &dyn VfsProvider,
    dir: &VfsPath,
    case_sensitive: bool,
) -> Result<HashMap<String, Option<bool>>, DomainError> {
    let mut names = HashMap::new();
    let mut cursors = PageCursors::default();
    let mut cursor = None;
    loop {
        let page = ListOptions {
            cursor: cursor.clone(),
            ..ListOptions::default()
        };
        let page = provider.list(dir, page).await?;
        for entry in &page.entries {
            if let Some(name) = entry.path.name() {
                let key = name_key(name, case_sensitive);
                names.insert(key, Some(entry.leads_to_folder()));
            }
        }
        cursor = cursors.follow(dir, cursor, page.cursor)?;
        if cursor.is_none() {
            return Ok(names);
        }
    }
}
