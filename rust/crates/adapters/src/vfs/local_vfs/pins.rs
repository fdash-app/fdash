//! Keeps a job from being led elsewhere: a folder path has to lead to one real folder for as long as the job runs.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use fdash_domain::{DomainError, VfsPath};
use fdash_os::fs::Folder;

use super::super::fs_error::{changed_error, fs_error};
use super::relation::equal_but_for_case;

/// The real folder that each folder path led to when the job first went through it. A link that is put in, taken away
/// or turned elsewhere on the way changes it; what the job itself renames, removes and makes again does not.
#[derive(Debug, Default)]
pub(super) struct Pins(Mutex<HashMap<PathBuf, PathBuf>>);

impl Pins {
    /// Checks that `folder`, reached as `path` by the names `key`, is where that path led before.
    pub(super) fn check(
        &self,
        key: &Path,
        folder: &Folder,
        path: &VfsPath,
        case_sensitive: bool,
    ) -> Result<(), DomainError> {
        let real = folder.real_path();
        let real = real.map_err(|error| fs_error(&error, path))?;
        let mut pins = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let first = match pins.entry(key.to_path_buf()) {
            Entry::Vacant(free) => {
                free.insert(real);
                return Ok(());
            }
            Entry::Occupied(known) => known.into_mut(),
        };
        let is_same = if case_sensitive {
            *first == real
        } else {
            equal_but_for_case(first.as_os_str(), real.as_os_str())
        };
        if is_same {
            return Ok(());
        }
        let message = "This folder leads elsewhere than when the job began";
        Err(changed_error(message, path))
    }
}
