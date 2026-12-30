//! Port: where an item of a local root is on this machine (desktop app, ADR-0062).

use std::fmt;

use fdash_domain::{DomainError, VfsPath};

/// Tells the real path of an item, for the system to open or show it. Only the desktop app asks: no route
/// of the core API and no message of a window leads here.
///
/// Errors: `NOT_FOUND` for an unknown root; `UNSUPPORTED` for a path in a mounted file and for one that
/// cannot be written as text.
pub trait ItemLocator: fmt::Debug + Send + Sync {
    /// The path as the system writes it. The item is not looked at.
    fn os_path(&self, path: &VfsPath) -> Result<String, DomainError>;
}
