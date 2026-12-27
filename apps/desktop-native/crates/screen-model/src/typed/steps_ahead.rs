//! The line of what the user did after a step whose record is not here yet. It begins with something that is for that
//! record; all that comes later stands behind it, so the plugin hears of everything in the order it was done.

use std::collections::VecDeque;
use std::rc::Rc;

use fdash_contracts::ScreenElement;
use fdash_json::WireText;

use super::drafts::{At, Draft, DraftValue, Drafts, text_value};
use super::edits::{TypedAt, edit_of, edits_until, redone};
use super::step::Step;
use super::unstored::{GoneTo, RowGoneTo, Typed, TypedAhead, Unstored};
use crate::described::{
    Id, ScreenDescription, id_of, is_disabled, is_same_field, kind_of, label_of, value_of,
};

/// What was typed into a field outside the details, or a cell, while its turn had not come.
#[derive(Debug, Clone)]
pub struct TypedElsewhere {
    pub at: At,
    pub value: DraftValue,
    /// The drawing it was typed into, and the field or the table that stood there.
    pub seen: u64,
    pub element: Rc<ScreenElement>,
}

/// What was typed into a field of the details, and where the last step of the user leads.
#[derive(Debug)]
pub struct TypedInto<'a> {
    pub element: &'a ScreenElement,
    pub value: DraftValue,
    pub at: Option<TypedAt>,
    pub gone_to: GoneTo,
}

/// What waits.
#[derive(Debug, Clone)]
pub enum Ahead {
    Typed(TypedAhead),
    /// Typed where it belongs to no record; only its turn has not come.
    Text(TypedElsewhere),
    Step(Box<Step>),
}

#[derive(Debug, Default)]
pub struct StepsAhead {
    line: VecDeque<Ahead>,
}

impl StepsAhead {
    pub fn is_empty(&self) -> bool {
        self.line.is_empty()
    }

    pub fn add(&mut self, next: Ahead) {
        let at = self.place_to_join(&next);
        match at.and_then(|at| self.line.get_mut(at)) {
            Some(last) => join(last, next),
            None => self.line.push_back(next),
        }
    }

    /// The user typed into a field of the details, for a record that is not here yet.
    pub fn type_into(&mut self, screen: &ScreenDescription, drafts: &Drafts, into: TypedInto) {
        let places = screen.elements.places();
        let place = places.place_of(id_of(into.element)).cloned();
        let place = place.unwrap_or_default();
        let is_text = matches!(into.element, ScreenElement::TextField(_));
        let old = shown_in(screen, drafts, id_of(into.element));
        let old = old.as_ref().map(text_value).unwrap_or_default();
        let text = match &into.value {
            DraftValue::Text(text) if is_text => Some(text.clone()),
            _ => None,
        };
        let typed = match &text {
            Some(text) => Typed::Text {
                edits: vec![edit_of(&old, text, into.at)],
                stood: vec![old],
            },
            None => Typed::Value(into.value),
        };
        let is_undo = into.at.is_some_and(|at| at.is_undo);
        let next = Ahead::Typed(TypedAhead {
            label: label_of(Some(into.element)),
            typed,
            record: places.record_of(&place).cloned(),
            place,
            gone_to: into.gone_to.clone(),
        });
        match text {
            Some(text) if is_undo && into.gone_to != GoneTo::Anywhere => self.undo(&next, &text),
            _ => self.add(next),
        }
    }

    /// The user took back something typed, so that `text` stands there again. Once it is what stood there before, nothing
    /// was typed: that was the text of another record. Nor does this record hear of an undo of what was typed for that one.
    fn undo(&mut self, next: &Ahead, text: &WireText) {
        let Some(at) = self.place_to_join(next) else {
            return;
        };
        let Some(Ahead::Typed(TypedAhead {
            typed: Typed::Text { edits, stood },
            ..
        })) = self.line.get_mut(at)
        else {
            return;
        };
        // Nor one that never stood here: the undo of the field knows it from the record before.
        let Some(left) = edits_until(stood, text) else {
            return;
        };
        edits.truncate(left);
        stood.truncate(left);
        if left == 0 {
            self.line.remove(at);
        }
    }

    /// Where the text stands that goes on with `next`.
    fn place_to_join(&self, next: &Ahead) -> Option<usize> {
        // What was typed into several fields by turns is one text of each.
        let texts = self.line.iter().enumerate().rev();
        let mut texts = texts.take_while(|(_, one)| !matches!(one, Ahead::Step(_)));
        let (at, last) = texts.find(|(_, one)| stand_in_one_place(one, next))?;
        goes_on(last, next).then_some(at)
    }

    /// The next one whose turn has come; `is_here`: the plugin has answered the last step.
    pub fn next(&mut self, is_here: bool) -> Option<Ahead> {
        let is_for_record = match self.line.front()? {
            Ahead::Typed(_) => true,
            Ahead::Text(_) => false,
            Ahead::Step(step) => step.is_for_record(),
        };
        if is_for_record && !is_here {
            return None;
        }
        self.line.pop_front()
    }

    /// The texts that wait, for a session that goes on after this one.
    pub fn unstored(&self) -> impl Iterator<Item = Unstored> {
        self.line.iter().filter_map(|one| match one {
            Ahead::Step(_) => None,
            Ahead::Typed(one) => {
                let text = text_of(one);
                (!text.is_empty()).then(|| Unstored {
                    at: At::Field(Id::default()),
                    kind: WireText::default(),
                    label: one.label.clone(),
                    draft: Draft::of(DraftValue::Text(text)),
                    may_return: true,
                    is_waiting: true,
                    ahead: Some(one.clone()),
                })
            }
            Ahead::Text(one) => Some(Unstored {
                at: one.at.clone(),
                kind: WireText::from(kind_of(&one.element)),
                label: label_of(Some(&one.element)),
                draft: Draft::of(one.value.clone()),
                may_return: true,
                is_waiting: true,
                ahead: None,
            }),
        })
    }

    /// The texts in fields and cells, with those that wait done to what stands there now.
    pub fn over(&self, drafts: &Drafts, screen: &ScreenDescription) -> Drafts {
        let mut shown = drafts.clone();
        for one in &self.line {
            match one {
                Ahead::Text(one) if is_there_still(one, screen) => {
                    shown.set(one.at.clone(), Draft::of(one.value.clone()));
                }
                Ahead::Typed(one) => {
                    let places = screen.elements.places();
                    // After a press it is for the record that showed, so it does not stand in the field of another one.
                    let is_elsewhere = matches!(one.gone_to, GoneTo::Anywhere | GoneTo::Unclear)
                        && places.record_of(&one.place) != one.record.as_ref();
                    if let Some(id) = places.id_at(&one.place).filter(|_| !is_elsewhere) {
                        let draft = value_at(one, screen, &shown, id);
                        shown.set(At::Field(id.clone()), draft);
                    }
                }
                Ahead::Text(_) | Ahead::Step(_) => {}
            }
        }
        shown
    }
}

fn stand_in_one_place(one: &Ahead, other: &Ahead) -> bool {
    match (one, other) {
        (Ahead::Text(one), Ahead::Text(other)) => one.at == other.at,
        (Ahead::Typed(one), Ahead::Typed(other)) => one.place == other.place,
        _ => false,
    }
}

/// Letters that follow each other in one field are one text.
fn goes_on(last: &Ahead, next: &Ahead) -> bool {
    match (last, next) {
        (Ahead::Text(last), Ahead::Text(next)) => {
            is_same_field(Some(&next.element), Some(&last.element))
        }
        (Ahead::Typed(last), Ahead::Typed(next)) => {
            last.record == next.record && last.gone_to == next.gone_to
        }
        _ => false,
    }
}

fn join(last: &mut Ahead, next: Ahead) {
    if let (
        Ahead::Typed(TypedAhead {
            typed: Typed::Text { edits, stood },
            ..
        }),
        Ahead::Typed(TypedAhead {
            typed:
                Typed::Text {
                    edits: more,
                    stood: also,
                },
            ..
        }),
    ) = (&mut *last, &next)
    {
        edits.extend_from_slice(more);
        stood.extend_from_slice(also);
    } else {
        *last = next;
    }
}

/// Whether the field, or the table of the cell, is the one that was typed into.
pub fn is_there_still(typed: &TypedElsewhere, screen: &ScreenDescription) -> bool {
    is_same_field(
        screen.elements.get(typed.at.element()),
        Some(&typed.element),
    )
}

/// What the field shows once it was done to it.
fn value_at(one: &TypedAhead, screen: &ScreenDescription, drafts: &Drafts, id: &Id) -> Draft {
    match &one.typed {
        Typed::Value(value) => Draft::of(value.clone()),
        Typed::Text { edits, .. } => {
            let now = shown_in(screen, drafts, id);
            let (text, caret) = redone(edits, &now.as_ref().map(text_value).unwrap_or_default());
            Draft {
                caret: Some(caret),
                ..Draft::of(DraftValue::Text(text))
            }
        }
    }
}

/// What stands in a field: what was typed there, else the plugin's value.
pub fn shown_in(screen: &ScreenDescription, drafts: &Drafts, id: &Id) -> Option<DraftValue> {
    let typed = drafts.get(&At::Field(id.clone()));
    typed
        .map(|draft| draft.value.clone())
        .or_else(|| screen.elements.get(id).and_then(value_of))
}

/// The text of its own that was typed, for telling that it is lost; empty when letters were only taken away.
pub fn text_of(one: &TypedAhead) -> WireText {
    match &one.typed {
        Typed::Value(value) => text_value(value),
        Typed::Text { edits, .. } => redone(edits, &WireText::default()).0,
    }
}

/// Where something typed ahead belongs, now that the plugin has answered the step; `None`: the record or the field is
/// gone.
pub fn place_of_typed(
    one: &TypedAhead,
    screen: &ScreenDescription,
    drafts: &Drafts,
) -> Option<(Id, Draft)> {
    let id = screen.elements.places().id_at(&one.place)?;
    let element = screen.elements.get(id)?;
    let is_right = is_for_these(&one.gone_to, &one.place, one.record.as_ref(), screen);
    if !is_right || is_disabled(element) {
        return None;
    }
    let draft = value_at(one, screen, drafts, id);
    if let ScreenElement::Select(select) = element {
        let is_choice = |key: &WireText| draft.value == DraftValue::Text(key.clone());
        select.options.iter().find(|one| is_choice(&one.key))?;
    }
    Some((id.clone(), draft))
}

/// Whether the details are those of the record that was typed for.
pub fn is_for_these(
    gone_to: &GoneTo,
    place: &WireText,
    record: Option<&WireText>,
    screen: &ScreenDescription,
) -> bool {
    let now = screen.elements.places().record_of(place);
    match gone_to {
        // Nobody can have meant to type for the record that a press leads to by itself.
        GoneTo::Unclear => false,
        GoneTo::Anywhere => record == now,
        GoneTo::Unknown => true,
        GoneTo::Row(row) => is_at(row, screen),
        GoneTo::Entered(record) => record.get().is_some_and(|record| Some(record) == now),
    }
}

/// Whether the row the user went to is there, and the plugin went along.
fn is_at(gone_to: &RowGoneTo, screen: &ScreenDescription) -> bool {
    let Some(table) = screen.elements.table(&gone_to.table) else {
        return true;
    };
    // Elsewhere the details may be of a row that nobody went to.
    if let (Some(there), Some(cursor)) = (&table.cursor, &gone_to.cursor)
        && there.row != *cursor
    {
        return false;
    }
    let cursor = gone_to.cursor.as_ref().unwrap_or(&gone_to.row);
    [&gone_to.row, cursor]
        .iter()
        .all(|key| screen.known_row(&gone_to.table, key).is_some())
}
