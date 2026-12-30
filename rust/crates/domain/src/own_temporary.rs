//! The names of fdash's own temporary items, which every system shows as hidden.

use crate::entry_name::EntryName;

/// A step's output before it is renamed into place.
pub(crate) const PARTIAL_PREFIX: &str = ".fdash-partial-";
/// An upload before it is renamed into place.
pub(crate) const UPLOAD_PREFIX: &str = ".fdash-upload-";
/// What a job put aside so that it can be undone.
pub(crate) const UNDO_PREFIX: &str = ".fdash-undo-";
/// Content before it is renamed into place.
pub const TEMPORARY_PREFIX: &str = ".fdash-tmp-";
/// The folder in which a root is tried out.
pub const PROBE_PREFIX: &str = ".fdash-probe-";

/// Whether `name` is that of a temporary item of fdash. It is hidden by its name: no system is asked, and nothing is
/// marked on it, which the final file would keep.
pub fn is_own_temporary_name(name: &EntryName) -> bool {
    let prefixes = [
        PARTIAL_PREFIX,
        UPLOAD_PREFIX,
        UNDO_PREFIX,
        TEMPORARY_PREFIX,
        PROBE_PREFIX,
    ];
    let name = name.as_bytes();
    prefixes
        .iter()
        .any(|prefix| name.starts_with(prefix.as_bytes()))
}
