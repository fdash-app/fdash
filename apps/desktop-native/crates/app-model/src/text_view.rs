//! The text of a file as lines, for the simplest of viewers.

use std::ops::Range;

#[derive(Debug, Clone, Default)]
pub(crate) struct TextView {
    /// `None` until it is read.
    pub content: Option<Result<TextLines, String>>,
    /// The line at the top.
    pub top: usize,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TextLines {
    text: String,
    lines: Vec<Range<usize>>,
}

impl TextLines {
    pub fn new(text: String) -> Self {
        let start = text.as_ptr().addr();
        let range = |line: &str| {
            let from = line.as_ptr().addr() - start;
            from..from + line.len()
        };
        let lines = text.lines().map(range).collect();
        Self { text, lines }
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn line(&self, index: usize) -> &str {
        let range = self.lines.get(index).cloned().unwrap_or_default();
        self.text.get(range).unwrap_or_default()
    }
}
