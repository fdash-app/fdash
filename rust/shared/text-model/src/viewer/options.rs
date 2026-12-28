//! How texts are shown, whichever file they come from.

use std::num::NonZeroUsize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextOptions {
    pub word_wrap: bool,
    pub line_numbers: bool,
    /// A line is cut when it has more bytes than this; `None`: than usual.
    pub break_lines_after: Option<NonZeroUsize>,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            word_wrap: true,
            line_numbers: false,
            break_lines_after: None,
        }
    }
}
