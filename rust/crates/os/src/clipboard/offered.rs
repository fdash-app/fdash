//! What is offered to other programs as files that are not on any disk, and where its bytes come from.

use super::Units;

/// A file or folder of an offer, a folder always before what is in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedItem {
    /// Relative to where it is pasted, the names joined by `\`, each safe on Windows.
    pub name: Units,
    pub folder: bool,
    /// Of a file, in bytes; `None`: not known.
    pub size: Option<u64>,
    /// Milliseconds since the Unix epoch.
    pub modified: Option<i64>,
}

/// It cannot be given. The program that asked hears of a failure, never of a shorter file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unavailable;

/// Gives what is offered when another program asks for it. `idle` is called again and again while it waits, as
/// the thread that asks has to go on answering the system.
pub trait OfferSource: Send + Sync {
    /// All of it, or nothing.
    fn list(&self, idle: &mut dyn FnMut()) -> Result<Vec<OfferedItem>, Unavailable>;

    /// The bytes of the item `item` of the list, from `from` on.
    fn open(&self, item: usize, from: u64) -> Result<Box<dyn OfferedContent>, Unavailable>;
}

/// The bytes of one file; dropping it ends the reading.
pub trait OfferedContent: Send {
    /// The next bytes; 0 only at the end of the file.
    fn read(&mut self, buffer: &mut [u8], idle: &mut dyn FnMut()) -> Result<usize, Unavailable>;
}
