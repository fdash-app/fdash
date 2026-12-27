//! What was typed in a session that ended before its plugin answered (a crash, a computer that slept). Each text goes
//! back into its field once; one whose field is not there is told, and goes back when the field appears before the user
//! goes on.

use super::notices::Notices;
use super::screen_session::Told;
use crate::described::ScreenDescription;
use crate::typed::{GoneTo, Unstored, place_of_typed, text_value};

/// Each text with the notice that told of it.
#[derive(Debug, Default)]
pub struct SessionBefore {
    left: Vec<(Unstored, Option<u64>)>,
}

impl SessionBefore {
    pub fn take(&mut self, unstored: Vec<Unstored>) {
        self.left = unstored.into_iter().map(|one| (one, None)).collect();
    }

    /// The user goes on: what is not back by now stays with its notice.
    pub fn is_over(&mut self) {
        self.left.clear();
    }

    pub fn put_back(&mut self, told: &mut Told, notices: &mut Notices, screen: &ScreenDescription) {
        if screen.version == 0 {
            return;
        }
        self.left.retain_mut(|(one, notice)| {
            if one.may_return && has_place(told, screen, one) {
                if let Some(notice) = notice {
                    notices.drop(*notice);
                }
                return false;
            }
            notice.get_or_insert_with(|| {
                let text = text_value(&one.draft.value);
                notices.not_stored(one.label.clone(), text, one.draft.problem.clone())
            });
            true
        });
    }
}

/// Puts a text into its field, if that is there.
fn has_place(told: &mut Told, screen: &ScreenDescription, one: &Unstored) -> bool {
    let Told { speech, texts, .. } = told;
    let Some(ahead) = &one.ahead else {
        return texts.put_back(speech, screen, one);
    };
    // Without a row to look for, nobody knows whether these details are the right ones.
    if !matches!(ahead.gone_to, GoneTo::Row(_)) {
        return false;
    }
    let Some((id, draft)) = place_of_typed(ahead, screen, texts.drafts()) else {
        return false;
    };
    texts.type_in_field(speech, screen, &id, draft, screen.version);
    true
}
