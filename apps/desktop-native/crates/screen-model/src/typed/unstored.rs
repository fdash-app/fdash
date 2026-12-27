//! What was typed before its record was there, and what a session leaves behind when it ends.

use std::cell::OnceCell;
use std::rc::Rc;

use fdash_json::WireText;

use super::drafts::{At, Draft, DraftValue};
use super::edits::TextEdit;
use super::steps_ahead::is_for_these;
use crate::described::{Id, ScreenDescription};

/// The row a step went to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowGoneTo {
    pub table: Id,
    pub row: WireText,
    /// The row under the cursor: this one after a move, or where it stood while another one was chosen.
    pub cursor: Option<WireText>,
}

/// Where the last step of the user leads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GoneTo {
    Row(RowGoneTo),
    /// Enter in a field of the details: what is typed next is for the record that it was for, if that stays. Known once
    /// the plugin hears of it; empty before, and when that record did not come.
    Entered(Rc<OnceCell<WireText>>),
    /// A press and the like: what is typed next is for the record that shows, if that stays.
    Anywhere,
    /// Pressed on the way to a row: nobody knows for which record.
    Unclear,
    /// To a row that is not known yet.
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Typed {
    /// What was done to the text, and what stood in the field before each edit, for an undo.
    Text {
        edits: Vec<TextEdit>,
        stood: Vec<WireText>,
    },
    /// The chosen value of another field.
    Value(DraftValue),
}

/// What was typed into a field of the details before they showed the record it is for.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedAhead {
    /// The field whatever the record (`DetailsPlaces`).
    pub place: WireText,
    pub label: WireText,
    pub typed: Typed,
    /// The record that the details showed then.
    pub record: Option<WireText>,
    pub gone_to: GoneTo,
}

/// What the user typed and the plugin did not answer before its session ended.
#[derive(Debug, Clone)]
pub struct Unstored {
    /// Of a text that waits for its record, and of a paste, only for telling: `may_return` or `ahead` say so.
    pub at: At,
    pub kind: WireText,
    pub label: WireText,
    pub draft: Draft,
    /// It may go back into its field. Not when it was there before: perhaps it is what ended the session.
    pub may_return: bool,
    /// The plugin has not answered it; otherwise it was refused, and stands in its field with the reason.
    pub is_waiting: bool,
    /// It waits for a record, so its place is not an id.
    pub ahead: Option<TypedAhead>,
}

/// Enter in a field of the details before they show the record it is for.
#[derive(Debug, Clone)]
pub struct EnteredField {
    place: WireText,
    gone_to: GoneTo,
    record: Option<WireText>,
    /// Whom what is typed next is for.
    next: Rc<OnceCell<WireText>>,
}

impl EnteredField {
    pub fn new(screen: &ScreenDescription, place: WireText, gone_to: GoneTo) -> Self {
        Self {
            record: screen.elements.places().record_of(&place).cloned(),
            place,
            gone_to,
            next: Rc::default(),
        }
    }

    pub fn next(&self) -> GoneTo {
        GoneTo::Entered(Rc::clone(&self.next))
    }

    /// Its turn has come. Answers the field as it is now, if it is there.
    pub fn arrived(&self, screen: &ScreenDescription) -> Option<Id> {
        let places = screen.elements.places();
        if is_for_these(&self.gone_to, &self.place, self.record.as_ref(), screen)
            && let Some(record) = places.record_of(&self.place)
        {
            // It arrives once.
            self.next.get_or_init(|| record.clone());
        }
        places.id_at(&self.place).cloned()
    }
}
