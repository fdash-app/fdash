//! The clipboard helper of the desktop app (ADR-0063): answers the questions of the app over its link, one by one.
//!
//! It is a process of its own, so that neither a program that hands its data over slowly nor an error here can
//! stop the app or the core. It logs no names: they are the user's.

mod answer;
mod serve;

pub use serve::{ServeError, serve};

use fdash_os::clipboard::{ClipboardError, ClipboardFiles, ClipboardLimits, Units};

/// The clipboard of the system, or what stands for it in a test.
pub trait Clipboard {
    /// Replaces what it holds.
    fn write(&mut self, cut: bool, record: &[u16], paths: &[Units]) -> Result<(), ClipboardError>;

    fn read(&mut self, limits: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError>;

    /// Empties it if it is still in the state `token`; whether it did.
    fn clear(&mut self, token: u32) -> Result<bool, ClipboardError>;
}
