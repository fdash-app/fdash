//! The texts the user typed, until the plugin has answered them: one of a field is on the way at a time, and the newest is
//! kept back meanwhile.

use std::collections::HashSet;

use fdash_contracts::{ScreenElement, ScreenRowCellsItem};
use fdash_contracts::{ScreenMessage, ScreenMessageChange, ScreenMessageEdit};
use fdash_json::WireText;

use super::drafts::{At, CellPlace, Draft, DraftValue, Drafts, text_problem, text_value};
use super::latest::Latest;
use super::unstored::Unstored;
use crate::described::{
    Id, ScreenDescription, is_disabled, is_refused, is_same_field, kind_of, label_of, value_of,
};
use crate::limits;
use crate::session::{Notices, Speech};

/// A text that goes out, and the drawing it was typed into, as the plugin takes it only for what stood there then.
#[derive(Debug, Clone)]
struct Change {
    value: DraftValue,
    seen: u64,
}

#[derive(Debug, Default)]
pub struct TypedTexts {
    changes: Latest<At, Change>,
    /// Those that a session before had left.
    returned: HashSet<At>,
    drafts: Drafts,
}

impl TypedTexts {
    /// What stands in fields and cells instead of the plugin's value.
    pub const fn drafts(&self) -> &Drafts {
        &self.drafts
    }

    /// Something waits for an answer.
    pub fn is_busy(&self) -> bool {
        self.changes.is_busy()
    }

    /// `draft`: as the user meant it; whether it is right is found out here.
    pub fn type_in_field(
        &mut self,
        speech: &mut Speech,
        screen: &ScreenDescription,
        id: &Id,
        draft: Draft,
        seen: u64,
    ) {
        let problem = match (screen.elements.get(id), &draft.value) {
            (None, _) => return,
            (Some(ScreenElement::TextField(field)), DraftValue::Text(text)) => {
                text_problem(field, text, limits::TEXT)
            }
            _ => None,
        };
        self.type_at(
            speech,
            At::Field(id.clone()),
            Draft { problem, ..draft },
            seen,
        );
    }

    pub fn type_in_cell(
        &mut self,
        speech: &mut Speech,
        screen: &ScreenDescription,
        cell: CellPlace,
        value: WireText,
        seen: u64,
    ) {
        let table = screen.elements.table(&cell.table);
        let column =
            table.and_then(|table| table.columns.iter().find(|one| one.key == cell.column));
        let problem = column.and_then(|column| text_problem(column, &value, limits::LABEL));
        let draft = Draft {
            problem,
            ..Draft::of(DraftValue::Text(value))
        };
        self.type_at(speech, At::Cell(cell), draft, seen);
    }

    /// What was kept back goes now, before something that builds on it.
    pub fn send_held(&mut self, speech: &mut Speech) {
        for (at, change) in self.changes.flush() {
            self.send(speech, at, change);
        }
    }

    /// The plugin has answered all messages up to `answers` and describes `screen`.
    pub fn answered(
        &mut self,
        (speech, notices): (&mut Speech, &mut Notices),
        answers: u64,
        before: &ScreenDescription,
        screen: &ScreenDescription,
    ) {
        // First what has no place any more, or the text would go to what stands there now.
        let gone: Vec<At> = self
            .drafts
            .keys()
            .filter(|at| !is_there(at, before, screen))
            .cloned()
            .collect();
        for at in gone {
            self.tell_lost(notices, &at, before);
            self.forget(&at);
        }
        for (at, change) in self.changes.answered(answers) {
            self.send(speech, at, change);
        }
        let settled = self.drafts.iter().filter(|(at, draft)| {
            !self.changes.is_waiting(at) && draft.problem.is_none() && !was_refused(at, screen)
        });
        let settled: Vec<At> = settled.map(|(at, _)| at.clone()).collect();
        for at in &settled {
            self.forget(at);
        }
    }

    fn forget(&mut self, at: &At) {
        self.drafts.remove(at);
        self.returned.remove(at);
        self.changes.forget(at);
    }

    /// What a new session has to put back or to tell, when this one has ended.
    pub fn unstored(&self, screen: &ScreenDescription) -> impl Iterator<Item = Unstored> {
        self.drafts.iter().map(|(at, draft)| {
            let element = screen.elements.get(at.element());
            Unstored {
                at: at.clone(),
                kind: WireText::from(element.map(kind_of).unwrap_or_default()),
                label: label_of(element),
                draft: draft.clone(),
                may_return: !self.returned.contains(at),
                is_waiting: self.changes.is_waiting(at),
                ahead: None,
            }
        })
    }

    /// Puts a text of the session before into its field. Answers whether it has a place, or is there already.
    pub fn put_back(
        &mut self,
        speech: &mut Speech,
        screen: &ScreenDescription,
        one: &Unstored,
    ) -> bool {
        let Some(element) = screen.elements.get(one.at.element()) else {
            return false;
        };
        let is_same = one.kind == kind_of(element) && label_of(Some(element)) == one.label;
        if !is_same || self.drafts.contains(&one.at) {
            return false;
        }
        match &one.at {
            At::Cell(cell) => {
                if screen.known_row(&cell.table, &cell.row).is_none() {
                    return false;
                }
                self.returned.insert(one.at.clone());
                let text = text_value(&one.draft.value);
                self.type_in_cell(speech, screen, cell.clone(), text, screen.version);
            }
            At::Field(id) => {
                if is_disabled(element) {
                    return false;
                }
                if value_of(element).as_ref() != Some(&one.draft.value) {
                    self.returned.insert(one.at.clone());
                    let draft = Draft::of(one.draft.value.clone());
                    self.type_in_field(speech, screen, id, draft, screen.version);
                }
            }
        }
        true
    }

    fn type_at(&mut self, speech: &mut Speech, at: At, draft: Draft, seen: u64) {
        let value = draft.value.clone();
        let is_right = draft.problem.is_none();
        self.drafts.set(at.clone(), draft);
        if is_right && let Some(change) = self.changes.offer(&at, Change { value, seen }) {
            self.send(speech, at, change);
        }
    }

    fn send(&mut self, speech: &mut Speech, at: At, Change { value, seen }: Change) {
        let n = speech.say(|n| match &at {
            At::Field(id) => ScreenMessage::Change(ScreenMessageChange {
                n,
                id: id.clone(),
                seen,
                value,
            }),
            At::Cell(cell) => ScreenMessage::Edit(ScreenMessageEdit {
                n,
                id: cell.table.clone(),
                seen,
                row: cell.row.clone(),
                column: cell.column.clone(),
                value: text_value(&value),
            }),
        });
        self.changes.sent(at, n);
    }

    /// What was typed into something that is gone and the plugin never heard of: it was held back, was no number or too
    /// long.
    fn tell_lost(&self, notices: &mut Notices, at: &At, before: &ScreenDescription) {
        let Some(draft) = self.drafts.get(at) else {
            return;
        };
        let is_of_record = before.elements.places().place_of(at.element()).is_some();
        if self.changes.is_held(at) || (draft.problem.is_some() && is_of_record) {
            let label = label_of(before.elements.get(at.element()));
            notices.not_stored(label, text_value(&draft.value), draft.problem.clone());
        }
    }
}

/// Whether the field or the column of a draft is still the same one. A row out of view is not known, which does not mean
/// that it is gone; its draft is settled by the answer.
fn is_there(at: &At, before: &ScreenDescription, screen: &ScreenDescription) -> bool {
    match at {
        At::Field(id) => is_same_field(screen.elements.get(id), before.elements.get(id)),
        At::Cell(cell) => column_of(cell, screen).is_some(),
    }
}

fn was_refused(at: &At, screen: &ScreenDescription) -> bool {
    match at {
        At::Field(id) => screen.elements.get(id).is_some_and(is_refused),
        At::Cell(cell) => {
            let row = screen.known_row(&cell.table, &cell.row);
            let cell = row
                .zip(column_of(cell, screen))
                .and_then(|(row, column)| row.cells.get(column));
            matches!(cell, Some(ScreenRowCellsItem::ScreenCell(cell)) if cell.refused)
        }
    }
}

fn column_of(cell: &CellPlace, screen: &ScreenDescription) -> Option<usize> {
    let columns = &screen.elements.table(&cell.table)?.columns;
    columns.iter().position(|column| column.key == cell.column)
}
