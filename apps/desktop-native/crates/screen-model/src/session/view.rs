//! What a renderer draws.

use std::collections::HashSet;

use fdash_contracts::ScreenElement;

use super::notices::Notices;
use super::table_view::TableView;
use crate::described::{Id, ScreenDescription};
use crate::ordered::Ordered;
use crate::typed::Drafts;

#[derive(Debug, Clone, Default)]
pub struct ScreenView {
    pub screen: ScreenDescription,
    /// What stands in fields and cells instead of the plugin's value.
    pub drafts: Drafts,
    pub tables: Ordered<Id, TableView>,
    /// Sections the user folded (`true`) or opened.
    pub folded: Ordered<Id, bool>,
    /// What fdash itself has to tell, above the screen.
    pub notices: Notices,
    /// Dialogs that came by themselves: they must not take a key that was meant for something else.
    pub unasked: HashSet<Id>,
}

/// The dialogs that nobody asked for: they came with an update that answers nothing the user pressed.
pub fn unasked_dialogs(
    known: &HashSet<Id>,
    before: &ScreenDescription,
    screen: &ScreenDescription,
    is_answer: bool,
) -> HashSet<Id> {
    // The handler of a button may still be at work after its press was answered.
    let is_busy = |one: &ScreenElement| matches!(one, ScreenElement::Button(one) if one.busy);
    let is_awaited = is_answer || before.elements.iter().any(is_busy);
    let dialogs = screen.elements.iter().filter_map(|one| match one {
        ScreenElement::Dialog(dialog) => Some(&dialog.id),
        _ => None,
    });
    let unasked = dialogs.filter(|id| {
        if before.elements.dialog(id).is_none() {
            !is_awaited
        } else {
            known.contains(*id)
        }
    });
    unasked.cloned().collect()
}
