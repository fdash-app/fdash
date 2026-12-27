//! What a session leaves to the one that shows the tab after it: what was typed and not stored, and what fdash told.

use fdash_contracts::ReadError;
use fdash_contracts::Wire as _;
use fdash_contracts::{
    CarriedScreen, CarriedText, CarriedTextCell, CarriedTextValue, CarriedTexts,
};

use super::notices::Notice;
use crate::typed::{At, CellPlace, Draft, DraftValue, Unstored};

#[derive(Debug, Clone, Default)]
pub struct Left {
    pub notices: Vec<Notice>,
    pub unstored: Vec<Unstored>,
}

impl Left {
    /// What came with a session from the other window.
    pub fn of_screen(carried: &CarriedScreen) -> Self {
        Self {
            notices: carried.notices.clone(),
            unstored: carried.texts.iter().map(unstored).collect(),
        }
    }

    /// What came from the other window without a session.
    pub fn of_texts(carried: &CarriedTexts) -> Result<Self, ReadError> {
        // The contract writes the same notices twice, so they are two types here.
        let notices = carried
            .notices
            .iter()
            .map(|one| Notice::read(one.to_json()));
        Ok(Self {
            notices: notices.collect::<Result<_, _>>()?,
            unstored: carried.texts.iter().map(unstored).collect(),
        })
    }
}

fn unstored(text: &CarriedText) -> Unstored {
    let table = text.id.clone();
    Unstored {
        at: match text.cell.clone() {
            Some(CarriedTextCell { row, column }) => At::Cell(CellPlace { table, row, column }),
            None => At::Field(table),
        },
        kind: text.r#type.clone(),
        label: text.label.clone(),
        draft: Draft::of(match text.value.clone() {
            CarriedTextValue::Text(text) => DraftValue::Text(text),
            CarriedTextValue::Bool(value) => DraftValue::Bool(value),
        }),
        may_return: true,
        is_waiting: text.is_waiting.unwrap_or_default(),
        ahead: None,
    }
}

/// A text that nobody stored: the plugin refused it, never heard of it as it is no number, or ended before it answered.
pub fn carried_text(one: Unstored) -> CarriedText {
    let (id, cell) = match one.at {
        At::Field(id) => (id, None),
        At::Cell(CellPlace { table, row, column }) => {
            (table, Some(CarriedTextCell { row, column }))
        }
    };
    CarriedText {
        id,
        r#type: one.kind,
        label: one.label,
        value: match one.draft.value {
            DraftValue::Text(text) => CarriedTextValue::Text(text),
            DraftValue::Bool(value) => CarriedTextValue::Bool(value),
        },
        cell,
        is_waiting: one.is_waiting.then_some(true),
    }
}
