//! The files in the clipboard of the system, on Windows (ADR-0063): paths, copy or cut, and a record of the caller's own.

#[cfg(windows)]
mod background;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod data_calls;
#[cfg(windows)]
mod data_object;
mod descriptor;
mod drop_files;
mod effect;
mod file_reader;
#[cfg(windows)]
mod file_stream;
#[cfg(windows)]
mod offer_thread;
mod offered;
#[cfg(windows)]
mod windows;

pub use descriptor::{DESCRIPTOR_BYTES, MOST_NAME_UNITS, descriptor};
pub use drop_files::{drop_files, paths_of_drop_files};
pub use effect::{DROP_COPY, DROP_MOVE, is_cut};
pub use file_reader::FileReader;
#[cfg(windows)]
pub use offer_thread::Offers;
pub use offered::{OfferSource, OfferedContent, OfferedItem, Unavailable};
#[cfg(windows)]
pub use windows::{clear_clipboard, read_clipboard, write_clipboard};

/// A text as UTF-16 units without a terminator, as Windows holds names: half a pair stays as it is.
pub type Units = Vec<u16>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardError {
    /// Another program holds the clipboard.
    Busy,
    /// It holds more than the caller takes.
    TooLarge,
    Failed,
}

/// What the clipboard holds of files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardFiles {
    pub cut: bool,
    pub paths: Vec<Units>,
    pub record: Option<Units>,
    /// The sequence number: another one after every write of any program.
    pub token: u32,
}

/// What a read takes at most.
#[derive(Debug, Clone, Copy)]
pub struct ClipboardLimits {
    pub paths: usize,
    /// In UTF-16 units; a longer record is left out.
    pub record: usize,
}
