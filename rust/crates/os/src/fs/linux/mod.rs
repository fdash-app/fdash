//! Files through open folders on Linux.

mod folder;
mod held_file;
mod mount_watch;
mod new_version;
mod root;

pub use folder::Folder;
pub(super) use folder::{close, set_mode, stats_of_open};
pub use held_file::HeldFile;
pub use mount_watch::{MountWatch, watch_mounts};
pub use new_version::NewVersion;
pub use root::{Root, real_path_of};
