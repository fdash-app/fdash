//! The files of the local filesystem.

mod awake_disk;
#[cfg(feature = "disk-faults")]
mod call_stop;
#[cfg(feature = "disk-faults")]
mod disk_faults;
mod disk_identity;
mod drive_paths;
mod drive_watch;
mod file_call_watch;
mod file_threads;
mod fs_error;
mod item_identity;
mod known_root;
#[cfg(any(unix, test))]
mod linux_disks;
mod local_item_locator;
mod local_root_registry;
mod local_roots;
mod local_vfs;
mod mount_ids;
mod mounts;
mod platform_names;
mod pooled_listing;
mod pooled_vfs;
mod probes;
mod remove_tree;
#[cfg(feature = "disk-faults")]
mod rename_stop;
mod root_of_path;
mod storage_places;
mod system_drives;
#[cfg(unix)]
mod unix_drives;
mod watched_root;
#[cfg(windows)]
mod windows_drives;

pub use crate::storage_folder::StorageFolder;
#[cfg(feature = "disk-faults")]
pub use disk_faults::DiskFaults;
pub use file_call_watch::FileCallWatch;
pub use local_item_locator::LocalItemLocator;
pub use local_root_registry::LocalRootRegistry;
pub use local_roots::{LocalRoot, LocalRoots};
pub use local_vfs::{LocalVfs, LocalVfsOptions};
pub use mounts::{mounted_folders, read_mounts};
pub(crate) use pooled_vfs::PooledVfs;
pub use system_drives::{Connected, Identity, SystemDrives};
