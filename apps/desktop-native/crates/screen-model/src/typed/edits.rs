//! What was done to a text, so that it can be done to another one. Places count UTF-16 units, as in the plugin's messages.

use fdash_json::WireText;

/// Where something was typed: how far the text before it was chosen, and where the caret stood after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypedAt {
    /// The first letter that was chosen, or where the caret stood.
    pub from: usize,
    pub caret: usize,
    /// It was not typed: the user took back what was typed before.
    pub is_undo: bool,
}

/// A place in a text by the letters before it or behind it: who types at the end does so however long the text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Before(usize),
    Behind(usize),
}

impl Place {
    fn in_text(self, length: usize) -> usize {
        match self {
            Self::Before(before) => before.min(length),
            Self::Behind(behind) => length.saturating_sub(behind),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    from: Place,
    to: Place,
    text: Vec<u16>,
}

/// What led from one text to the next. Without `at` nobody knows, so the new text takes the place of the old one.
pub fn edit_of(before: &WireText, after: &WireText, at: Option<TypedAt>) -> TextEdit {
    let before: Vec<u16> = before.units().collect();
    let after: Vec<u16> = after.units().collect();
    let Some(at) = at else {
        return TextEdit {
            from: Place::Before(0),
            to: Place::Behind(0),
            text: after,
        };
    };
    let length = before.len();
    let caret = at.caret.min(after.len());
    // What stands behind the caret was there before.
    let to = length.saturating_sub(after.len() - caret);
    let most = at.from.min(to).min(caret);
    let same = before.iter().zip(&after).take(most);
    let from = same.take_while(|(old, new)| old == new).count();
    // An emptied field is empty for the next record too, letter by letter or not.
    let is_from_end = length == 0 || (at.from >= length && from > 0);
    TextEdit {
        from: if is_from_end {
            Place::Behind(length - from)
        } else {
            Place::Before(from)
        },
        to: if to >= length {
            Place::Behind(length - to)
        } else {
            Place::Before(to)
        },
        text: after.get(from..caret).unwrap_or_default().to_vec(),
    }
}

/// Does the same to another text. Answers it with the place of the caret after the last edit.
pub fn redone<'a>(
    edits: impl IntoIterator<Item = &'a TextEdit>,
    onto: &WireText,
) -> (WireText, usize) {
    let mut text: Vec<u16> = onto.units().collect();
    let mut caret = text.len();
    for edit in edits {
        let from = edit.from.in_text(text.len());
        let to = edit.to.in_text(text.len()).max(from);
        text.splice(from..to, edit.text.iter().copied());
        caret = from + edit.text.len();
    }
    (WireText::from_utf16(&text), caret)
}

/// How many edits are left after an undo that led back to `text`; `stood`: what stood in the field before each. `None`:
/// that never did.
pub fn edits_until(stood: &[WireText], text: &WireText) -> Option<usize> {
    stood.iter().rposition(|one| one == text)
}
