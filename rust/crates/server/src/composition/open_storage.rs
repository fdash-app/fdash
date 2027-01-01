//! The roots of the storage that `FDASH_STORAGE` says (ADR-0064), opened.

use std::path::{self, Path};
use std::sync::Arc;

use fdash_adapters::config::{PathRules, STORAGE_VARIABLE, Storage, parse_storage};
use fdash_adapters::vfs::{
    LocalItemLocator, LocalRootRegistry, StorageFolder, SystemDrives, read_mounts,
};
use fdash_application::ports::{Clock, Drives, ItemLocator as _};
use fdash_core_api::PathStyles;
use fdash_domain::{PathStyle, VfsPath};

use super::start_core::told;
use crate::environment::{Environment, Installation};

/// The roots and what the core tells and hides of them.
pub(super) struct OpenedStorage {
    pub(super) roots: Arc<LocalRootRegistry>,
    /// The disks of the machine, where the storage is those.
    pub(super) drives: Option<Arc<dyn Drives>>,
    /// The folders of the storage, which no error body may show.
    pub(super) os_paths: Vec<String>,
    /// The home folder as a path in the storage; none without one or when it is in none.
    pub(super) home: Option<VfsPath>,
}

pub(super) async fn open_storage(
    environment: &Environment,
    installation: &Installation,
    home: Option<&Path>,
    clock: &Arc<dyn Clock>,
) -> Result<OpenedStorage, String> {
    let value = environment.text(STORAGE_VARIABLE);
    let storage = parse_storage(value.as_deref(), PathRules::NATIVE);
    let mut drives: Option<Arc<dyn Drives>> = None;
    let folders = match storage.map_err(|error| error.to_string())? {
        Storage::Listed(folders) => folders,
        Storage::Drives => {
            let system = SystemDrives::new().map_err(|error| error.message)?;
            drives = Some(Arc::new(system));
            Vec::new()
        }
        Storage::Mounts => mounts(installation)?,
    };
    let roots = LocalRootRegistry::open_with(&folders, drives.clone(), clock);
    let roots = Arc::new(roots.map_err(|error| told(&error))?);
    // Before anything is served: a stored path names a removable disk by what only the disk tells (ADR-0066).
    // No other drive is asked, and none holds this up for long.
    roots
        .look_beyond_places()
        .await
        .map_err(|error| told(&error))?;
    let locator = LocalItemLocator::new(Arc::clone(&roots));
    Ok(OpenedStorage {
        drives,
        os_paths: folders.iter().map(os_path).collect(),
        home: home.and_then(|home| locator.item_at(home.as_os_str()).ok().flatten()),
        roots,
    })
}

/// The mounted folders, without those of fdash itself.
fn mounts(installation: &Installation) -> Result<Vec<StorageFolder>, String> {
    let absolute = |folder: &Path| {
        path::absolute(folder).map_err(|error| format!("{}: {error}", folder.display()))
    };
    let state = absolute(installation.state_dir())?;
    let app = absolute(&installation.app_dir)?;
    let folders = read_mounts(&[&state, &app]);
    folders.map_err(|error| format!("The mounted folders cannot be read: {error}"))
}

fn os_path(folder: &StorageFolder) -> String {
    folder.path.to_string_lossy().into_owned()
}

/// [`path_style`] as the core asks it, again each time.
pub(super) fn path_styles(roots: &Arc<LocalRootRegistry>) -> PathStyles {
    let roots = Arc::clone(roots);
    PathStyles::new(move || path_style(&roots))
}

/// How this system writes paths: the one place that decides it. The letters are those of the disks that are
/// there now.
fn path_style(roots: &LocalRootRegistry) -> PathStyle {
    if cfg!(windows) {
        PathStyle::Windows(roots.drive_letters())
    } else {
        PathStyle::TextForm
    }
}
