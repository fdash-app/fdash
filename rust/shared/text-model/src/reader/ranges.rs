//! What is asked of the bytes of a file, what is answered, and what that tells of the file.

/// A part of a file as the core answers it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RangeAnswer {
    pub bytes: Vec<u8>,
    /// The size of the whole file now.
    pub size: u64,
    /// Another text when the file was changed.
    pub version: Option<String>,
}

/// Bytes to ask for, up to but not including `to`; fewer come when the file ends before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeAsk {
    pub id: u64,
    pub from: u64,
    pub to: u64,
}

/// Some of the bytes are not here yet; they will be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing;

/// What an answer told of the file, for every view of it ([`crate::TextView::told`]).
#[must_use = "every view of the file has to be told"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// The question of [`FileBytes::refresh`] is answered.
    Refreshed,
    /// The file is not the one that was read before: all of it was dropped.
    Replaced,
    /// Bytes did not come.
    NotRead(WhyNotRead),
}

/// Why bytes of a file did not come. The app has words for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhyNotRead {
    /// The core said so, or nothing came of it.
    Failed(String),
    /// Again and again fewer came than the file has.
    TooShort,
    /// It was changed again each time before enough of it was here.
    ChangesTooFast,
}
