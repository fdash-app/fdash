//! What the user does in a session, now or once its turn has come.

use std::rc::Rc;

use fdash_json::WireText;

use super::closed_parts::ClosedPart;
use super::screen_session::{ScreenSession, Told};
use super::user_action::UserAction;
use crate::described::{Id, label_of};
use crate::typed::{
    Ahead, At, CellPlace, Draft, DraftValue, EnteredField, GoneTo, RowGoneTo, Step, TypedAhead,
    TypedAt, TypedElsewhere, TypedInto, is_there_still, place_of_typed, shown_in, text_of,
    text_value,
};

impl ScreenSession {
    /// The user changed a field. `at`: where in its text, as far as the renderer knows it.
    pub fn change(&mut self, id: &Id, typed: DraftValue, at: Option<TypedAt>) {
        let screen = self.view.screen.clone();
        let Some(element) = screen.elements.by_id.get(id) else {
            return;
        };
        self.before.is_over();
        let is_early = screen.elements.places().place_of(id).is_some() && self.is_on_the_way();
        // On the way to another record nothing of this one is undone any more.
        let is_staying = !is_early || self.gone_to == GoneTo::Anywhere;
        let (value, at) = if is_staying {
            self.came_along.meant(id, typed, at)
        } else {
            (typed, at)
        };
        if is_early {
            let into = TypedInto {
                element,
                value,
                at,
                gone_to: self.gone_to.clone(),
            };
            self.ahead.type_into(&screen, &self.view.drafts, into);
            self.go_on();
        } else {
            self.type_at(At::Field(id.clone()), value);
        }
        self.changed();
    }

    /// The user edited a cell.
    pub fn edit(&mut self, cell: CellPlace, value: WireText) {
        self.before.is_over();
        self.type_at(At::Cell(cell), DraftValue::Text(value));
        self.changed();
    }

    /// Everything else the user does. What was typed before goes first, as the plugin may build on it.
    pub fn act(&mut self, action: UserAction) {
        let screen = self.view.screen.clone();
        self.before.is_over();
        let is_under_way = self.is_under_way();
        let entered = match &action {
            UserAction::Submit { id } if is_under_way => {
                let place = screen.elements.places().place_of(id).cloned();
                place.map(|place| EnteredField::new(&screen, place, self.gone_to.clone()))
            }
            _ => None,
        };
        self.gone_to = self.led_to(&action, entered.as_ref());
        let closes = match &action {
            UserAction::Dismiss { id } => ClosedPart::by(&screen, id),
            _ => None,
        };
        if let Some(part) = &closes {
            self.closed.close(part.clone());
            self.hide_closed();
        }
        let paste = match &action {
            UserAction::Paste { id, lines, .. } => Some(self.pastes.add(id, lines)),
            _ => None,
        };
        self.step(Step::Act {
            action: Box::new(action),
            seen: screen.version,
            entered,
            paste,
            closes,
        });
        self.changed();
    }

    /// Where the user is after an action.
    fn led_to(&self, action: &UserAction, entered: Option<&EnteredField>) -> GoneTo {
        let row = match action {
            UserAction::Select { row, to, .. } => to.as_ref().or(row.as_ref()),
            UserAction::Open { row, .. } => Some(row),
            _ => None,
        };
        let table = action.id();
        if let Some(row) = row.filter(|_| self.view.screen.elements.table(table).is_some()) {
            let view = self.tables.views().get(table);
            return GoneTo::Row(RowGoneTo {
                table: table.clone(),
                row: row.clone(),
                cursor: view.and_then(|view| view.cursor.row.clone()),
            });
        }
        match entered {
            Some(entered) => entered.next(),
            None if self.is_on_the_way() && self.gone_to != GoneTo::Anywhere => GoneTo::Unclear,
            None => GoneTo::Anywhere,
        }
    }

    /// The user moved the cursor of a table to a place.
    pub fn cursor_to(&mut self, table: &Id, at: i64) {
        let Some(gone_to) = self.tables.move_to(&self.view.screen, table, at) else {
            return;
        };
        self.before.is_over();
        let row = match &gone_to {
            GoneTo::Row(to) => Some(to.row.clone()),
            _ => None,
        };
        self.gone_to = gone_to;
        self.moved(table.clone(), row);
        self.changed();
    }

    fn type_at(&mut self, at: At, value: DraftValue) {
        let screen = &self.view.screen;
        let Some(element) = screen.elements.by_id.get(at.element()) else {
            return;
        };
        let typed = TypedElsewhere {
            at,
            value,
            seen: screen.version,
            element: Rc::clone(element),
        };
        if self.is_ahead() {
            self.ahead.add(Ahead::Text(typed));
        } else {
            self.type_now(typed);
        }
    }

    fn type_now(&mut self, typed: TypedElsewhere) {
        let TypedElsewhere {
            at, value, seen, ..
        } = typed;
        let Told { speech, texts, .. } = &mut self.told;
        let screen = &self.view.screen;
        match at {
            At::Field(id) => texts.type_in_field(speech, screen, &id, Draft::of(value), seen),
            At::Cell(cell) => texts.type_in_cell(speech, screen, cell, text_value(&value), seen),
        }
    }

    /// The cursor of a table went to a row: the plugin hears of it.
    pub(super) fn moved(&mut self, table: Id, row: Option<WireText>) {
        self.step(Step::Move { table, row });
    }

    /// Does it now, or once its turn has come.
    fn step(&mut self, step: Step) {
        let is_entered = matches!(
            step,
            Step::Act {
                entered: Some(_),
                ..
            }
        );
        if is_entered || self.is_ahead() {
            self.ahead.add(Ahead::Step(Box::new(step)));
        } else {
            self.step_now(step);
        }
    }

    fn step_now(&mut self, step: Step) {
        let (action, seen, entered, paste, closes) = match step {
            Step::Move { table, row } => {
                let screen = &self.view.screen;
                self.tables.tell_move(&mut self.told, screen, &table, row);
                return;
            }
            Step::Act {
                action,
                seen,
                entered,
                paste,
                closes,
            } => (action, seen, entered, paste, closes),
        };
        let is_press = matches!(
            *action,
            UserAction::Press { .. } | UserAction::Open { .. } | UserAction::Submit { .. }
        );
        let field = entered.and_then(|entered| entered.arrived(&self.view.screen));
        let (action, seen) = match field {
            Some(id) => (
                Box::new(UserAction::Submit { id }),
                self.view.screen.version,
            ),
            None => (action, seen),
        };
        let n = self.told.say_step(|n| action.message(n, seen));
        if is_press {
            self.pressed = n;
        }
        if let Some(paste) = paste {
            self.pastes.said(paste, n);
        }
        if let Some(part) = closes {
            self.closed.said(&part, n);
        }
    }

    /// Whether the plugin still has to answer a step of the user, so the details may be of another record soon.
    fn is_under_way(&self) -> bool {
        self.told.stepped_at > self.answers || self.tables.is_moving(self.answers)
    }

    fn is_on_the_way(&self) -> bool {
        self.is_ahead() || self.is_under_way()
    }

    /// Does what waited, as far as its turn has come.
    pub(super) fn go_on(&mut self) {
        while let Some(next) = self.ahead.next(!self.is_under_way()) {
            match next {
                Ahead::Step(step) => self.step_now(*step),
                Ahead::Text(typed) => {
                    if is_there_still(&typed, &self.view.screen) {
                        self.type_now(typed);
                    } else {
                        let label = label_of(Some(&typed.element));
                        self.lost(label, text_value(&typed.value));
                    }
                }
                Ahead::Typed(typed) => self.type_ahead_now(&typed),
            }
        }
    }

    fn type_ahead_now(&mut self, typed: &TypedAhead) {
        let screen = &self.view.screen;
        let Told { speech, texts, .. } = &mut self.told;
        if let Some((id, draft)) = place_of_typed(typed, screen, texts.drafts()) {
            let own = shown_in(screen, texts.drafts(), &id);
            self.came_along.add(&id, &typed.typed, own.as_ref());
            texts.type_in_field(speech, screen, &id, draft, screen.version);
            return;
        }
        let text = text_of(typed);
        if !text.is_empty() {
            self.lost(typed.label.clone(), text);
        }
    }

    fn lost(&mut self, label: WireText, text: WireText) {
        self.view.notices.not_stored(label, text, None);
    }
}
