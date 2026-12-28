//! What is selected, and copying it. A selection is a range of bytes, so it stays when the text goes out of sight.

use crate::reader::{Missing, TextFile, index, shown, steps};

/// The most that is copied: it is read whole, beside the text that is shown.
pub(crate) const MOST_COPIED: u64 = 2 * 1024 * 1024;

#[derive(Debug, Default)]
pub(crate) struct Selection {
    range: Option<(u64, u64)>,
}

impl Selection {
    /// The selected bytes, never none of them.
    pub(crate) fn range(&self) -> Option<(u64, u64)> {
        self.range.filter(|(from, to)| from < to)
    }

    pub(crate) fn set(&mut self, from: u64, to: u64) {
        self.range = Some((from, to));
    }

    pub(crate) fn clear(&mut self) {
        self.range = None;
    }
}

/// What was selected when it was to be copied: read first, whatever is selected meanwhile.
#[derive(Debug, Default)]
pub(crate) struct Copying {
    range: Option<(u64, u64)>,
    text: Option<String>,
}

impl Copying {
    pub(crate) fn start(&mut self, range: Option<(u64, u64)>) {
        self.range = range;
    }

    pub(crate) fn end(&mut self) {
        self.range = None;
    }

    pub(crate) fn go_on(&mut self, file: &mut TextFile) {
        if let Some((from, to)) = self.range
            && let Ok(text) = copied(file, from, to)
        {
            self.range = None;
            self.text = Some(text);
        }
    }

    pub(crate) fn take(&mut self) -> Option<String> {
        self.text.take()
    }
}

/// The text of some bytes as it is in the file, without the breaks at which long lines are cut.
pub(crate) fn copied(file: &mut TextFile, from: u64, to: u64) -> Result<String, Missing> {
    let charset = file.charset.clone();
    let bytes = file.bytes.read(from, to)?;
    let mut text = String::with_capacity(index(to.saturating_sub(from)));
    let mut before = None;
    for (_, step) in steps(&bytes, &charset) {
        // A line break of two characters is one.
        if before == Some('\r') && step.character == Some('\n') {
            text.pop();
        }
        before = step.character;
        text.push(shown(before));
    }
    Ok(text)
}
