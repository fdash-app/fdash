//! A text that the user edits: how it is, and what the plugin does with it.
use std::ops::Range;

use serde_json::{Value, json};

use super::drawing::text;
use super::open_file::OpenScreenFile;
use super::text_view::{KeyAct, LineAct, TextAct, TextSearch, TextView, text_view};
use crate::TextEncoding;
use crate::text::{Text, named};

/// Whether a text can be edited. fdash itself says above it why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditState {
    Editing,
    /// It is only read, as another tab or window edits it.
    Elsewhere,
    /// It is only read, as the screen wants it so or the file cannot be changed where it is.
    ReadOnly,
    /// It is only read, as it is larger than what fdash lets edit.
    TooLarge,
}

/// What ends a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnd {
    /// Line feed, as on Linux and macOS.
    Lf,
    /// Carriage return and line feed, as on Windows.
    CrLf,
    /// Carriage return.
    Cr,
}

/// A text that the user edits, for `ui.text_edit("Text", &edit)`. fdash keeps what is typed, also when the tab or the plugin ends, undoes
/// it, saves the file and asks when somebody else changed it. The plugin says what is to be done and hears how it is, but never the text;
/// the screen is drawn again when something here changes. What is saved can be read as every file. A clone is the same one.
///
/// What needs no choice goes to a button as it is: `ui.button("Save").does(self.edit.save())`. fdash does it at once then, also while the
/// plugin is busy or away, and disables the button itself while it would do nothing. A handler can answer it too, and work waits for it, as
/// with a [`TextView`].
#[derive(Clone)]
pub struct TextEdit(pub(crate) TextView);

/// The text of a file to edit. Make it once, in `open`: `let edit = text_edit(&open_text(&file));`.
pub fn text_edit(text: &Text<OpenScreenFile>) -> TextEdit {
    TextEdit(text_view(text))
}

impl TextEdit {
    /// `None` until the text is there.
    pub fn state(&self) -> Option<EditState> {
        Some(match text(&self.0.edit(), "state") {
            "editing" => EditState::Editing,
            "elsewhere" => EditState::Elsewhere,
            "readOnly" => EditState::ReadOnly,
            "tooLarge" => EditState::TooLarge,
            _ => return None,
        })
    }

    /// It is not what the file has.
    pub fn is_changed(&self) -> bool {
        self.is("isChanged")
    }

    pub fn is_saving(&self) -> bool {
        self.is("isSaving")
    }

    pub fn can_undo(&self) -> bool {
        self.is("canUndo")
    }

    pub fn can_redo(&self) -> bool {
        self.is("canRedo")
    }

    /// The one the file is written in.
    pub fn encoding(&self) -> Option<TextEncoding> {
        named(self.told("encoding")?.as_str()?)
    }

    /// What ends a new line: that which the file has most of.
    pub fn line_end(&self) -> Option<LineEnd> {
        match text(&self.0.edit(), "lineEnd") {
            "lf" => Some(LineEnd::Lf),
            "crlf" => Some(LineEnd::CrLf),
            "cr" => Some(LineEnd::Cr),
            _ => None,
        }
    }

    pub fn has_mixed_line_ends(&self) -> bool {
        self.is("hasMixedLineEnds")
    }

    /// The line of the cursor, counted from 1; `None` while the text is only read.
    pub fn line(&self) -> Option<u64> {
        self.0.edit().get("line")?.as_u64()
    }

    /// Where the cursor is in its line, counted from 1.
    pub fn column(&self) -> Option<u64> {
        self.0.edit().get("column")?.as_u64()
    }

    /// In bytes, as it would be saved.
    pub fn size(&self) -> Option<u64> {
        self.told("size")?.as_u64()
    }

    /// How the search goes, while the element has a [`search`](super::ShownEdit::search).
    pub fn search(&self) -> Option<TextSearch> {
        TextSearch::told(&self.told("search")?)
    }

    /// How many matches the last [`replace_all`](Self::replace_all) replaced, until the text or the search is another one.
    pub fn replaced(&self) -> Option<u64> {
        self.0.edit().get("replaced")?.as_u64()
    }

    /// Why the text cannot be read or was not saved, in the words that fdash shows.
    pub fn problem(&self) -> Option<String> {
        self.0.problem()
    }

    fn is(&self, name: &str) -> bool {
        self.0.edit().get(name) == Some(&Value::Bool(true))
    }

    /// Of the text to edit, or of the view while it is only read.
    fn told(&self, name: &str) -> Option<Value> {
        let own = self.0.edit().get(name).cloned();
        own.or_else(|| self.0.told(name))
    }

    /// Saves what is typed by now, with the preview that every plan has.
    pub fn save(&self) -> KeyAct {
        self.0.key_act("save")
    }

    /// Without the preview, for a plugin with `"permissions": { "changes": "direct" }`.
    pub fn save_directly(&self) -> KeyAct {
        self.0.key(json!({ "do": "save", "directly": true }))
    }

    pub fn undo(&self) -> KeyAct {
        self.0.key_act("undo")
    }

    pub fn redo(&self) -> KeyAct {
        self.0.key_act("redo")
    }

    /// Writes the text as UTF-8 from the next time it is saved, which can be undone.
    pub fn to_utf8(&self) -> KeyAct {
        self.0.key_act("toUtf8")
    }

    /// Puts the [`replacement`](super::ShownEdit::replacement) in the place of the selected match and goes to the next one; where no match
    /// is selected it goes to the next one and changes nothing.
    pub fn replace(&self) -> KeyAct {
        self.0.key_act("replace")
    }

    /// Replaces every match, which one undo takes back; [`replaced`](Self::replaced) says how many it were. A text that would grow past
    /// what fdash keeps stays as it is, and fdash says so.
    pub fn replace_all(&self) -> KeyAct {
        self.0.key_act("replaceAll")
    }

    /// Goes to the next match, from the end back to the first one.
    pub fn find_next(&self) -> KeyAct {
        self.0.find_next()
    }

    pub fn find_previous(&self) -> KeyAct {
        self.0.find_previous()
    }

    /// As [`TextView::find_match`].
    pub fn find_match(&self, number: u64) -> TextAct {
        self.0.find_match(number)
    }

    /// Goes to a byte of the text as it would be saved.
    pub fn go_to(&self, byte: u64) -> TextAct {
        self.0.go_to(byte)
    }

    /// As [`TextView::go_to_line`].
    pub fn go_to_line(&self, line: u64) -> LineAct {
        self.0.go_to_line(line)
    }

    pub fn go_to_end(&self) -> KeyAct {
        self.0.go_to_end()
    }

    /// Selects bytes of the text and goes there; `None` selects nothing.
    pub fn select(&self, range: impl Into<Option<Range<u64>>>) -> TextAct {
        self.0.select(range)
    }
}

/// A [`TextView`] or a [`TextEdit`], for `ui.text_place`.
pub trait AnyTextView: sealed::Sealed {
    #[doc(hidden)]
    fn view(&self) -> &TextView;
}

impl AnyTextView for TextView {
    fn view(&self) -> &TextView {
        self
    }
}

impl AnyTextView for TextEdit {
    fn view(&self) -> &TextView {
        &self.0
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::TextView {}
    impl Sealed for super::TextEdit {}
}
