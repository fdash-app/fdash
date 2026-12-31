//! The clipboard helper of the desktop app (ADR-0063): answers the questions of the app over its link, one by one, and gives the
//! files of an offer when another program pastes them.
//!
//! It is a process of its own, so that neither a program that hands its data over slowly nor an error here can
//! stop the app or the core. It logs no names: they are the user's.

mod answer;
mod link;
mod names;
mod offers;
mod serve;

pub use serve::{ServeError, serve};

use std::sync::Arc;

use fdash_os::clipboard::{ClipboardError, ClipboardFiles, ClipboardLimits, OfferSource, Units};

/// The clipboard of the system, or what stands for it in a test.
pub trait Clipboard {
    /// Replaces what it holds.
    fn write(&mut self, cut: bool, record: &[u16], paths: &[Units]) -> Result<(), ClipboardError>;

    fn read(&mut self, limits: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError>;

    /// Empties it if it is still in the state `token`; whether it did.
    fn clear(&mut self, token: u32) -> Result<bool, ClipboardError>;

    /// Replaces what it holds with files that `source` gives when they are pasted, and the record.
    fn offer(&mut self, record: &[u16], source: Arc<dyn OfferSource>)
    -> Result<(), ClipboardError>;

    /// The end of the helper: what can no more be given is taken back.
    fn close(&mut self);
}
