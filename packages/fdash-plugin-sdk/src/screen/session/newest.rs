//! Draws the view as everything is now.
use std::rc::Rc;

use super::Session;
use crate::log::LogLevel;
use crate::screen::drawing::Drawing;
use crate::screen::error::Error;
use crate::screen::text_view::drawing;
use crate::screen::ui::written;

/// Stands above the screen as it was before.
pub(super) fn not_drawn(why: &str) -> String {
    let problem = format!("The screen could not be drawn again: {why}");
    problem.chars().take(crate::screen::limits::LABEL).collect()
}

impl Session {
    /// After a step of a viewer, before anything of the next file is drawn.
    pub(super) fn note_step(&mut self) {
        if std::mem::take(&mut self.cx.shared.borrow_mut().has_stepped) {
            self.ages.stepped(self.told.version + 1);
            self.known.borrow_mut().runs.stepped();
        }
    }

    /// Nothing while the screen opens, or when it failed.
    pub(super) fn newest(&mut self) -> Option<Rc<Drawing>> {
        self.note_step();
        if self.is_closed || !self.cx.is_open() {
            return None;
        }
        if !self.is_stale {
            return self.drawn.clone();
        }
        let next = self.cx.state.borrow().as_deref().map(|state| {
            let write = || {
                let drawn = drawing(|| written(Drawing::new(&self.known), state));
                let has_moved = std::mem::take(&mut self.known.borrow_mut().has_moved);
                (drawn, has_moved)
            };
            let (mut drawn, has_moved) = write();
            if has_moved {
                // Parts before the element have read the state as it was.
                (drawn, _) = write();
            }
            let (mut next, children) = drawn;
            next.finish(children, state.keys());
            next
        })?;
        self.is_stale = false;
        self.is_view_broken = next.failed.is_some();
        let Some(why) = next.failed else {
            for advice in self.advice.drawn(&next) {
                self.advise(Some(advice));
            }
            self.drawn = Some(Rc::new(next));
            return self.drawn.clone();
        };
        let error = Error::new(why);
        self.log(LogLevel::Error, "The view of the screen failed", &error);
        let Some(before) = &self.drawn else {
            self.fail(error);
            return None;
        };
        // The screen before stays, with its state: what the user does next may put it right.
        self.drawn = Some(Rc::new(before.below(&not_drawn(error.message()))));
        self.drawn.clone()
    }
}
