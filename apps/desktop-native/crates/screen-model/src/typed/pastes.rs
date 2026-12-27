//! Pasted cells, until they are answered.

use fdash_json::WireText;

use super::drafts::{At, Draft, DraftValue};
use super::unstored::Unstored;
use crate::described::{Id, ScreenDescription, label_of};

#[derive(Debug, Clone)]
struct Paste {
    token: u64,
    id: Id,
    text: WireText,
    /// Of the message, once it was said.
    n: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct Pastes {
    waiting: Vec<Paste>,
    last: u64,
}

/// What was pasted, as the user can paste it again.
pub fn pasted_text(lines: &[Vec<WireText>]) -> WireText {
    let mut units: Vec<u16> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if at > 0 {
            units.push(u16::from(b'\n'));
        }
        for (column, cell) in line.iter().enumerate() {
            if column > 0 {
                units.push(u16::from(b'\t'));
            }
            units.extend(cell.units());
        }
    }
    WireText::from_utf16(&units)
}

impl Pastes {
    /// Answers what [`Pastes::said`] takes.
    pub fn add(&mut self, id: &Id, lines: &[Vec<WireText>]) -> u64 {
        self.last += 1;
        self.waiting.push(Paste {
            token: self.last,
            id: id.clone(),
            text: pasted_text(lines),
            n: None,
        });
        self.last
    }

    pub fn said(&mut self, token: u64, n: u64) {
        for paste in self.waiting.iter_mut().filter(|one| one.token == token) {
            paste.n = Some(n);
        }
    }

    pub fn answered(&mut self, answers: u64) {
        self.waiting
            .retain(|paste| paste.n.is_none_or(|n| n > answers));
    }

    pub fn unstored(&self, screen: &ScreenDescription) -> impl Iterator<Item = Unstored> {
        self.waiting.iter().map(|paste| Unstored {
            at: At::Field(paste.id.clone()),
            kind: WireText::from("table"),
            label: label_of(screen.elements.get(&paste.id)),
            draft: Draft::of(DraftValue::Text(paste.text.clone())),
            may_return: false,
            is_waiting: true,
            ahead: None,
        })
    }
}
