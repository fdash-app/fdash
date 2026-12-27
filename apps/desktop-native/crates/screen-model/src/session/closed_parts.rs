//! What lies over the screen and the user closed: dialogs by their id, details that cover the list by their record (a
//! plugin chooses both names, so they are kept apart). fdash closes them itself, so what the user does next reaches what
//! they see then, whenever the plugin answers; and a plugin that does not take them away must not keep the user in them.

use std::collections::HashSet;
use std::rc::Rc;

use fdash_contracts::{
    CarriedScreenClosed, CarriedScreenClosedDialogsItem, CarriedScreenClosedRecordsItem,
};
use fdash_contracts::{SCREEN_ROOT, ScreenElement};

use crate::described::{Elements, Id, ScreenDescription};
use crate::ordered::Ordered;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClosedPart {
    Dialog(Id),
    Record(Id),
}

impl ClosedPart {
    /// What a `dismiss` of this element closes.
    pub fn by(screen: &ScreenDescription, id: &Id) -> Option<Self> {
        if screen.elements.dialog(id).is_some() {
            return Some(Self::Dialog(id.clone()));
        }
        let details = screen.elements.split(id)?.details.as_ref()?;
        Some(Self::Record(details.record.clone()))
    }
}

/// Each part with the number of the message that said it is closed; none while that waits.
type Closed = Ordered<Id, Option<u64>>;

#[derive(Debug, Clone, Default)]
pub struct ClosedParts {
    dialogs: Closed,
    records: Closed,
}

impl ClosedParts {
    pub fn from(carried: &CarriedScreenClosed) -> Self {
        let dialogs = carried
            .dialogs
            .iter()
            .map(|one| (one.id.clone(), Some(one.n)));
        let records = carried
            .records
            .iter()
            .map(|one| (one.id.clone(), Some(one.n)));
        Self {
            dialogs: dialogs.collect(),
            records: records.collect(),
        }
    }

    /// For the window that goes on with the session.
    pub fn carried(&self) -> CarriedScreenClosed {
        let dialogs = self
            .dialogs
            .iter()
            .map(|(id, n)| CarriedScreenClosedDialogsItem {
                id: id.clone(),
                n: n.unwrap_or_default(),
            });
        let records = self
            .records
            .iter()
            .map(|(id, n)| CarriedScreenClosedRecordsItem {
                id: id.clone(),
                n: n.unwrap_or_default(),
            });
        CarriedScreenClosed {
            dialogs: dialogs.collect(),
            records: records.collect(),
        }
    }

    /// The number of the message that said it is known now, when the part is still closed.
    pub fn said(&mut self, part: &ClosedPart, n: u64) {
        let known = match part {
            ClosedPart::Dialog(id) => self.dialogs.get_mut(id),
            ClosedPart::Record(id) => self.records.get_mut(id),
        };
        if let Some(known) = known {
            *known = Some(n);
        }
    }

    pub fn close(&mut self, part: ClosedPart) {
        match part {
            ClosedPart::Dialog(id) => self.dialogs.set(id, None),
            ClosedPart::Record(id) => self.records.set(id, None),
        }
    }

    /// The screen without what the user closed.
    pub fn hidden_in(&self, screen: &ScreenDescription) -> ScreenDescription {
        if self.is_empty() {
            return screen.clone();
        }
        let mut by_id = screen.elements.by_id.clone();
        for element in screen.elements.iter() {
            match element {
                // The details stay described: they stand beside the list as soon as there is room.
                ScreenElement::Split(split) => {
                    let mut split = split.clone();
                    if let Some(details) = &mut split.details {
                        details.open &= !self.records.contains(&details.record);
                    }
                    by_id.set(split.id.clone(), Rc::new(ScreenElement::Split(split)));
                }
                ScreenElement::Screen(root) if root.id == SCREEN_ROOT => {
                    let mut root = root.clone();
                    root.children.retain(|id| !self.dialogs.contains(id));
                    by_id.set(root.id.clone(), Rc::new(ScreenElement::Screen(root)));
                }
                _ => {}
            }
        }
        ScreenDescription {
            elements: Rc::new(Elements::new(by_id)),
            ..screen.clone()
        }
    }

    /// Keeps those that stay closed after an update. One that went is forgotten, so it shows when it comes back; and so is
    /// one that is still described after the plugin answered something the user pressed later (`pressed`), as that may have
    /// opened it again. While the plugin still works on closing a dialog (`busy`) it is on its way out.
    pub fn answered(&mut self, screen: &ScreenDescription, pressed: u64, answers: u64) {
        let details = screen.elements.iter().filter_map(|one| match one {
            ScreenElement::Split(split) => split.details.as_ref().filter(|details| details.open),
            _ => None,
        });
        let covering: HashSet<&Id> = details.map(|details| &details.record).collect();
        let is_asked_again = |n: &Option<u64>| n.is_some_and(|n| pressed > n) && answers >= pressed;
        self.dialogs.retain(|id, n| {
            let dialog = screen.elements.dialog(id);
            dialog.is_some_and(|dialog| dialog.busy || !is_asked_again(n))
        });
        self.records
            .retain(|record, n| covering.contains(record) && !is_asked_again(n));
    }

    fn is_empty(&self) -> bool {
        self.dialogs.is_empty() && self.records.is_empty()
    }
}
