//! The system calls on files.
//!
//! A path below a [`Root`] is followed as the system follows it, also through links to anywhere. From the folder that
//! was opened on, items are reached by one name at a time and without following links.

mod file;
mod file_time;
mod item_looks;
mod link;
#[cfg(target_os = "linux")]
mod linux;
mod not_carried;
mod replace_error;
mod stats;
#[cfg(windows)]
mod windows;

pub use file::File;
pub use file_time::FileTime;
pub use item_looks::ItemLooks;
pub use link::{LinkAhead, StoredLink};
#[cfg(target_os = "linux")]
pub use linux::{Folder, HeldFile, MountWatch, NewVersion, Root, real_path_of, watch_mounts};
pub use not_carried::NotCarried;
pub use replace_error::ReplaceError;
pub use stats::{ItemKind, ItemLook, Stats};
#[cfg(windows)]
pub use windows::{
    DriveType, Folder, HeldFile, NewVersion, Root, Volume, VolumeWatch, drive_letters, drive_type,
    is_external_bus, real_path_of, volume_at, volume_id, watch_volumes,
};
