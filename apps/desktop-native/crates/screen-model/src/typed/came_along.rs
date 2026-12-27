//! The texts that came along to the record they were typed for. The undo of a field still knows it as it was when they
//! were typed, so it brings back the text of the record before: here that becomes the text of this one.

use std::collections::HashMap;

use fdash_json::WireText;

use super::drafts::{DraftValue, text_value};
use super::edits::{TextEdit, TypedAt, edits_until, redone};
use super::unstored::Typed;
use crate::described::{Elements, Id};

/// A text that was typed over the one of the record before, and is done to this one's.
#[derive(Debug, Clone)]
struct Came {
    edits: Vec<TextEdit>,
    /// What stood in the field where it was typed, before each edit.
    stood: Vec<WireText>,
    /// What stood in the field where it belongs.
    own: WireText,
}

#[derive(Debug, Clone, Default)]
pub struct CameAlong {
    fields: HashMap<Id, Came>,
}

impl CameAlong {
    /// `id`: the field where the text belongs; `own`: what stands there.
    pub fn add(&mut self, id: &Id, typed: &Typed, own: Option<&DraftValue>) {
        let Typed::Text { edits, stood } = typed else {
            return;
        };
        let text = own.map(text_value).unwrap_or_default();
        // The details may have shown several records on the way, and what was typed over each goes on with the one before.
        if let Some(last) = self.fields.get_mut(id)
            && redone(&last.edits, &last.own).0 == text
        {
            last.edits.extend_from_slice(edits);
            last.stood.extend_from_slice(stood);
            return;
        }
        let came = Came {
            edits: edits.clone(),
            stood: stood.clone(),
            own: text,
        };
        self.fields.insert(id.clone(), came);
    }

    /// What the user means by a change to `value`, when an undo led to it.
    pub fn meant(
        &self,
        id: &Id,
        value: DraftValue,
        at: Option<TypedAt>,
    ) -> (DraftValue, Option<TypedAt>) {
        let came = at.filter(|at| at.is_undo).and_then(|_| self.fields.get(id));
        let left = came.and_then(|came| {
            let left = edits_until(&came.stood, &text_value(&value))?;
            Some(redone(came.edits.iter().take(left), &came.own).0)
        });
        match left {
            Some(text) => (DraftValue::Text(text), None),
            None => (value, at),
        }
    }

    /// Forgets the fields that are not there any more.
    pub fn keep_only(&mut self, elements: &Elements) {
        self.fields.retain(|id, _| elements.get(id).is_some());
    }
}
