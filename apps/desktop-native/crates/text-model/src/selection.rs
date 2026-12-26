//! What is selected, and copying it. A selection is a range of bytes, so it stays when the text goes out of sight.

use crate::bytes::{Missing, index};
use crate::encoding::steps;
use crate::file::TextFile;
use crate::lines::shown;

/// The most that is copied: it is read whole, beside the text that is shown.
pub const MOST_COPIED: u64 = 2 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct Selection {
    range: Option<(u64, u64)>,
}

impl Selection {
    /// The selected bytes, never none of them.
    pub fn range(&self) -> Option<(u64, u64)> {
        self.range.filter(|(from, to)| from < to)
    }

    /// Whether the user began to select, be it nothing yet.
    pub fn is_begun(&self) -> bool {
        self.range.is_some()
    }

    pub fn set(&mut self, from: u64, to: u64) {
        self.range = Some((from, to));
    }

    pub fn clear(&mut self) {
        self.range = None;
    }
}

/// The text of some bytes as it is in the file, without the breaks at which long lines are cut.
pub fn copied(file: &mut TextFile, from: u64, to: u64) -> Result<String, Missing> {
    let encoding = file.encoding;
    let bytes = file.bytes.read(from, to)?;
    let mut text = String::with_capacity(index(to.saturating_sub(from)));
    let mut before = None;
    for (_, step) in steps(&bytes, encoding) {
        // A line break of two characters is one.
        if before == Some('\r') && step.character == Some('\n') {
            text.pop();
        }
        before = step.character;
        text.push(shown(before));
    }
    Ok(text)
}
