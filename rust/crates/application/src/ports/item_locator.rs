//! Port: between an item of a local root and its path on this machine (desktop app, ADR-0062).

use std::ffi::OsStr;
use std::fmt;

use fdash_domain::{DomainError, VfsPath};

/// Tells the real path of an item, for the system to open or show it, and which item a path of the system
/// is, for files that came through its clipboard. Only the desktop app asks: no route of the core API and
/// no message of a window leads here.
pub trait ItemLocator: fmt::Debug + Send + Sync {
    /// The path as the system writes it. The item is not looked at.
    ///
    /// Errors: `NOT_FOUND` for an unknown root; `UNSUPPORTED` for a path in a mounted file and for one
    /// that cannot be written as text.
    fn os_path(&self, path: &VfsPath) -> Result<String, DomainError>;

    /// The item that `os_path` names, in the innermost root that holds it as an item (else the root it
    /// is); `None` when no root holds it. Only the text is read: compared as the root's disk compares
    /// names, without following a link.
    ///
    /// Errors: `UNSUPPORTED` for a path that is not absolute, has `..`, or has a name that no item of
    /// fdash can have.
    fn item_at(&self, os_path: &OsStr) -> Result<Option<VfsPath>, DomainError>;
}
