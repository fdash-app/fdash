//! Files through open folders on Windows.

mod drive_kind;
mod extras;
mod folder;
mod held_file;
mod listing;
mod native;
mod new_version;
mod root;
mod security;
mod stats;
mod volume;
mod volume_watch;

pub use drive_kind::{DriveType, drive_type, is_external_bus, volume_id};
pub use folder::Folder;
pub(super) use folder::close;
pub use held_file::HeldFile;
pub use new_version::NewVersion;
pub use root::{Root, real_path_of};
pub(super) use stats::stats_of_open;
pub use volume::{Volume, drive_letters, volume_at};
pub use volume_watch::{VolumeWatch, watch_volumes};
