//! How texts are shown, whichever file they come from.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextOptions {
    pub word_wrap: bool,
    pub line_numbers: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            word_wrap: true,
            line_numbers: false,
        }
    }
}
