//! How texts are shown, whichever file they come from.

/// The options of the viewer, which are settings of the plugin that shows texts in the web app.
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

impl TextOptions {
    pub const fn is_on(self, option: TextOption) -> bool {
        match option {
            TextOption::WordWrap => self.word_wrap,
            TextOption::LineNumbers => self.line_numbers,
        }
    }

    /// Switches one, and says what it is now.
    pub const fn toggle(&mut self, option: TextOption) -> bool {
        match option {
            TextOption::WordWrap => self.word_wrap = !self.word_wrap,
            TextOption::LineNumbers => self.line_numbers = !self.line_numbers,
        }
        self.is_on(option)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOption {
    WordWrap,
    LineNumbers,
}
