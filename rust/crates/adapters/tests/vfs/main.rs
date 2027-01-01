//! Local roots on real folders.

#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test prepares files and looks at them"
)]

mod changes;
mod child_counts;
mod drives;
mod expected_disk;
mod file_time;
mod folder;
#[cfg(windows)]
mod held_files;
mod hidden;
mod identify_items;
mod item_identity;
mod links;
mod listing;
mod locate_item;
mod overlapping_roots;
mod pooled;
mod probes;
mod reading;
mod renaming;
mod shortcuts;
mod sticks;
mod timing;
mod upload_job;
