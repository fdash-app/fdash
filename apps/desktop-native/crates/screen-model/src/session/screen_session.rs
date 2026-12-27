//! The state of one opened screen on the side of the renderer: takes the updates of the plugin and what the user does,
//! and says what to draw and what to tell the plugin.
//!
//! No letter is refused: `TypedTexts` keeps it until the plugin has answered it, `StepsAhead` while its record is not here
//! yet.

use std::rc::Rc;

use fdash_contracts::{CarriedScreen, CarriedScreenFoldedItem};
use fdash_contracts::{ScreenCall, ScreenUpdate};
use fdash_contracts::{ScreenMessage, ScreenMessageRepeat};
use fdash_json::WireText;

use super::before::SessionBefore;
use super::carried::{Left, carried_text};
use super::closed_parts::ClosedParts;
use super::notices::{Notice, Notices, not_stored};
use super::speech::Speech;
use super::tables_told::TablesTold;
use super::view::{ScreenView, unasked_dialogs};
use crate::described::{Id, ScreenDescription, follows, kept, label_of, structure_problem};
use crate::typed::{
    CameAlong, GoneTo, Pastes, StepsAhead, TypedTexts, Unstored, pasted_text, text_value,
};

/// How the plugin hears of what the user did.
#[derive(Debug, Default)]
pub struct Told {
    pub speech: Speech,
    pub texts: TypedTexts,
    /// The last step that may lead to another record.
    pub stepped_at: u64,
}

impl Told {
    /// What was typed before goes first, as the plugin may build on it.
    pub fn say_step(&mut self, make: impl FnOnce(u64) -> ScreenMessage) -> u64 {
        self.texts.send_held(&mut self.speech);
        self.stepped_at = self.speech.say(make);
        self.stepped_at
    }
}

#[derive(Debug, Default)]
pub struct ScreenSession {
    pub(super) view: ScreenView,
    /// As the plugin described it, with what the user closed.
    described: ScreenDescription,
    pub(super) closed: ClosedParts,
    pub(super) told: Told,
    /// The last message the plugin has answered, and the last press.
    pub(super) answers: u64,
    pub(super) pressed: u64,
    pub(super) ahead: StepsAhead,
    pub(super) came_along: CameAlong,
    pub(super) gone_to: GoneTo,
    pub(super) before: SessionBefore,
    pub(super) tables: TablesTold,
    pub(super) pastes: Pastes,
    is_repeating: bool,
}

impl ScreenSession {
    /// The session as the window left it that had it before.
    pub fn from_window(carried: &CarriedScreen) -> Self {
        let folded = carried.folded.iter();
        let view = ScreenView {
            folded: folded.map(|one| (one.id.clone(), one.is_folded)).collect(),
            ..ScreenView::default()
        };
        Self {
            view,
            closed: ClosedParts::from(&carried.closed),
            told: Told {
                speech: Speech::from(carried.said),
                ..Told::default()
            },
            pressed: carried.pressed,
            tables: TablesTold::from(&carried.tables),
            ..Self::default()
        }
    }

    pub const fn view(&self) -> &ScreenView {
        &self.view
    }

    /// The messages that leave now, in order.
    pub fn take_messages(&mut self) -> Vec<ScreenMessage> {
        self.told.speech.take()
    }

    /// For what is told to the plugin besides what the user does in the screen.
    pub fn say(&mut self, make: impl FnOnce(u64) -> ScreenMessage) -> u64 {
        self.told.speech.say(make)
    }

    /// The plugin has answered everything, and nothing waits to be said.
    pub fn is_settled(&self) -> bool {
        self.ahead.is_empty()
            && !self.told.texts.is_busy()
            && self.answers >= self.told.speech.said()
    }

    /// Something the user typed waits for its record, so it cannot be sent yet.
    pub fn is_ahead(&self) -> bool {
        !self.ahead.is_empty()
    }

    /// Takes an update of the plugin. Answers what the plugin asks of fdash, or why the screen cannot be drawn.
    pub fn update(&mut self, update: ScreenUpdate) -> Result<Vec<ScreenCall>, String> {
        let before = self.described.clone();
        let answers = update.answers;
        if !follows(&before, &update) {
            if update.version > before.version && !self.is_repeating {
                self.repeat();
            }
            return Ok(update.calls.unwrap_or_default());
        }
        if update.whole {
            self.is_repeating = false;
        }
        let screen = before.with_update(&update, self.tables.asked());
        if !Rc::ptr_eq(&screen.elements, &before.elements)
            && let Some(problem) = structure_problem(&screen.elements)
        {
            return Err(problem);
        }
        let is_answer = self.pressed > self.answers && self.pressed <= answers;
        self.follow_cursors(&before, &screen, answers);
        self.described = screen;
        self.answers = answers;
        self.pastes.answered(answers);
        self.closed.answered(&self.described, self.pressed, answers);
        self.view.screen = self.closed.hidden_in(&self.described);
        if before.version != 0 {
            kept(
                &mut self.view.folded,
                &self.described.elements,
                &before.elements,
            );
        }
        self.view.unasked =
            unasked_dialogs(&self.view.unasked, &before, &self.described, is_answer);
        let Told { speech, texts, .. } = &mut self.told;
        let notices = &mut self.view.notices;
        texts.answered((speech, notices), answers, &before, &self.view.screen);
        self.came_along.keep_only(&self.described.elements);
        // The cursors come after what was typed before them.
        self.tables
            .answered(&mut self.told, &self.view.screen, answers);
        self.before
            .put_back(&mut self.told, &mut self.view.notices, &self.view.screen);
        self.go_on();
        self.changed();
        Ok(update.calls.unwrap_or_default())
    }

    /// The cursors of the tables after an update, and where the user is then.
    fn follow_cursors(
        &mut self,
        before: &ScreenDescription,
        screen: &ScreenDescription,
        answers: u64,
    ) {
        let is_later = self.is_ahead();
        if let Some(pushed) = self.tables.updated(before, screen, answers, is_later) {
            if let GoneTo::Row(to) = &pushed
                && is_later
            {
                self.moved(to.table.clone(), Some(to.row.clone()));
            }
            self.gone_to = pushed;
        }
        if let GoneTo::Row(to) = &mut self.gone_to {
            self.tables.with_cursor_now(to);
        }
    }

    /// Something was lost, perhaps also what was asked for before: asks for the whole screen.
    pub fn repeat(&mut self) {
        self.is_repeating = true;
        self.say(|n| ScreenMessage::Repeat(ScreenMessageRepeat { n }));
    }

    /// Takes over what was typed in the session before this one, whose plugin did not answer it. Comes before the first
    /// update.
    pub fn go_on_from(&mut self, before: Left) {
        self.view.notices = Notices::from(before.notices);
        self.before.take(before.unstored);
    }

    /// What was typed or pasted and has no answer.
    pub fn unstored(&self) -> Vec<Unstored> {
        let screen = &self.view.screen;
        let texts = self.told.texts.unstored(screen);
        let waiting = self.ahead.unstored().chain(self.pastes.unstored(screen));
        texts.chain(waiting).collect()
    }

    /// What the session after this one goes on with.
    pub fn left(&self) -> Left {
        Left {
            notices: self.view.notices.list().to_vec(),
            unstored: self.unstored(),
        }
    }

    /// For the window that goes on with this session, which is settled.
    pub fn carried(&self, session: WireText) -> CarriedScreen {
        let folded = self.view.folded.iter();
        let folded = folded.map(|(id, is_folded)| CarriedScreenFoldedItem {
            id: id.clone(),
            is_folded: *is_folded,
        });
        CarriedScreen {
            session,
            said: self.told.speech.said(),
            pressed: self.pressed,
            closed: self.closed.carried(),
            folded: folded.collect(),
            tables: self.tables.carried(),
            texts: self.unstored().into_iter().map(carried_text).collect(),
            notices: self.view.notices.list().to_vec(),
        }
    }

    /// Says what is kept back, as no answer can be waited for any more.
    pub fn flush(&mut self) {
        self.told.texts.send_held(&mut self.told.speech);
    }

    /// Tells the user something above the screen.
    pub fn tell(&mut self, news: Notice) {
        self.view.notices.tell(news);
    }

    /// The user has read a notice.
    pub fn forget(&mut self, n: u64) {
        self.view.notices.drop(n);
    }

    /// fdash did not take a message to the plugin: what was typed or pasted with it is told as lost.
    pub fn refused(&mut self, message: &ScreenMessage) {
        let (id, text) = match message {
            ScreenMessage::Change(one) => (&one.id, text_value(&one.value)),
            ScreenMessage::Edit(one) => (&one.id, one.value.clone()),
            ScreenMessage::Paste(one) => (&one.id, pasted_text(&one.lines)),
            _ => return,
        };
        let label = label_of(self.described.elements.get(id));
        self.tell(not_stored(label, text, None));
    }

    /// The rows of a table that are in view now, from `first` up to `end`.
    pub fn show_rows(&mut self, table: &Id, first: i64, end: i64) {
        self.tables
            .show(&mut self.told, &self.view.screen, table, (first, end));
    }

    pub fn fold(&mut self, section: Id, is_folded: bool) {
        self.view.folded.set(section, is_folded);
    }

    /// Shows the texts and tables as they are now.
    pub(super) fn changed(&mut self) {
        self.view.drafts = self.ahead.over(self.told.texts.drafts(), &self.view.screen);
        self.view.tables = self.tables.views().clone();
    }

    pub(super) fn hide_closed(&mut self) {
        self.view.screen = self.closed.hidden_in(&self.described);
    }
}
