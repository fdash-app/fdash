//! The handlers of the author, and what they have begun.
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use serde_json::Value;

use super::watch::Watch;
use super::{Place, Session};
use crate::log::LogLevel;
use crate::screen::by_name::ByName;
use crate::screen::drawing::{Drawing, text};
use crate::screen::error::Result;
use crate::screen::work::{AnyWork, LocalFuture, Once, Paste};

pub(super) struct AtWork {
    place: Option<Place>,
    /// What the user pressed.
    pressed: Option<String>,
    /// Which run of the handler at this place it is.
    number: u64,
    future: LocalFuture<Result>,
    /// The dialog or panel that the user closed with it.
    closes: Option<String>,
    watch: Option<Watch>,
    pasted: Option<(Rc<Pasted>, String)>,
}

/// Cells that one paste changes, some of them later.
struct Pasted {
    rows: Vec<String>,
    edited: RefCell<ByName<()>>,
    paste: Paste,
}

impl AtWork {
    /// The user sees what the handler did at once.
    pub fn answer_is_drawn(&mut self, now: Option<&Drawing>) {
        if let Some(watch) = &mut self.watch {
            watch.answered(now);
        }
    }
}

impl Session {
    /// What nobody did, such as a timer: an older failure still stands. What the handler begins runs until it waits, so that what it asks
    /// for goes out with this update.
    pub(super) fn run_aside(
        &mut self,
        place: Option<Place>,
        handler: impl FnOnce(&mut dyn Any) -> AnyWork,
    ) {
        let number = self.known.borrow_mut().runs.begin(place.as_ref());
        let Some(work) = self.cx.change(handler) else {
            return;
        };
        self.take_up(place, number, work, None);
    }

    /// What nobody did, as soon as there is a state that can hear of it.
    pub(super) fn tell(&mut self, listener: Once) {
        match self.cx.is_open() {
            true => self.run_aside(None, listener),
            false => self.cx.listeners.borrow_mut().early.push(listener),
        }
    }

    pub(super) fn tell_early(&mut self) {
        if self.cx.is_open() {
            let early = std::mem::take(&mut self.cx.listeners.borrow_mut().early);
            for listener in early {
                self.run_aside(None, listener);
            }
        }
    }

    /// Polls what goes on beside the handlers, in the order in which it began. The listeners hear each piece of news before the next.
    pub(super) fn go_on_beside(&mut self, waker: &mut Context<'_>) {
        let mut at = 0;
        loop {
            let begun = std::mem::take(&mut self.cx.shared.borrow_mut().begun);
            self.beside.extend(begun);
            let Some(one) = self.beside.get_mut(at) else {
                return;
            };
            match one.as_mut().poll(waker) {
                Poll::Ready(()) => drop(self.beside.remove(at)),
                Poll::Pending => at += 1,
            }
            let news = std::mem::take(&mut self.cx.shared.borrow_mut().news);
            for listener in news {
                self.tell(listener);
            }
        }
    }

    fn take_up(
        &mut self,
        place: Option<Place>,
        number: u64,
        work: AnyWork,
        pasted: Option<(Rc<Pasted>, String)>,
    ) {
        let ended = match work {
            AnyWork::Nothing => Ok(()),
            AnyWork::Failed(error) => Err(error),
            AnyWork::Paste(paste) => return self.paste(paste),
            AnyWork::Future(start) => {
                let mut future = start(self.cx.clone());
                let mut waker = Context::from_waker(Waker::noop());
                self.cx.shared.borrow_mut().is_step = false;
                match future.as_mut().poll(&mut waker) {
                    Poll::Ready(ended) => ended,
                    Poll::Pending => {
                        let is_step = self.cx.shared.borrow().is_step;
                        if let Some(place) = place.as_ref().filter(|_| !is_step) {
                            self.known.borrow_mut().runs.works(place);
                        }
                        self.works.push(AtWork {
                            place,
                            pressed: None,
                            number,
                            future,
                            closes: None,
                            watch: None,
                            pasted,
                        });
                        self.is_stale = true;
                        return;
                    }
                }
            }
        };
        self.ended(place.as_ref(), number, ended, pasted);
    }

    fn paste(&mut self, mut paste: Paste) {
        let cells = std::mem::take(&mut paste.cells);
        let mut rows: Vec<String> = cells.iter().map(|cell| cell.row.clone()).collect();
        rows.dedup();
        let table = std::mem::take(&mut paste.table);
        let pasted = Rc::new(Pasted {
            rows,
            edited: RefCell::default(),
            paste,
        });
        for cell in cells {
            let place = Place {
                id: table.clone(),
                row: Some(cell.row.clone()),
                in_row: Some(cell.column),
                is_button: false,
                is_enter: false,
            };
            let number = self.known.borrow_mut().runs.begin(Some(&place));
            let part = Some((Rc::clone(&pasted), cell.row));
            self.take_up(Some(place), number, cell.work, part);
        }
        self.pasted(pasted);
    }

    /// Tells the author once all cells are done.
    fn pasted(&mut self, pasted: Rc<Pasted>) {
        let Some(Pasted {
            rows,
            edited,
            paste,
        }) = Rc::into_inner(pasted)
        else {
            return;
        };
        let edited = edited.into_inner();
        let rows = rows.into_iter().filter(|row| edited.get(row).is_some());
        let rows: Vec<_> = rows.collect();
        if let Some(done) = paste.done.filter(|_| !rows.is_empty()) {
            self.run_aside(None, |state| done(state, rows));
        }
    }

    fn ended(
        &mut self,
        place: Option<&Place>,
        number: u64,
        ended: Result,
        pasted: Option<(Rc<Pasted>, String)>,
    ) {
        let ended = match ended {
            // The button has a newer step by now.
            Err(error) if error.is_overtaken => Ok(()),
            ended => ended,
        };
        if let Err(error) = &ended {
            self.log(LogLevel::Warn, "A handler of the screen failed", error);
        }
        let error = ended.as_ref().err();
        self.note_step();
        self.known.borrow_mut().runs.end(place, number, error);
        if let Some((pasted, row)) = pasted {
            if ended.is_ok() {
                pasted.edited.borrow_mut().put(&row, ());
            }
            self.pasted(pasted);
        }
    }

    /// Polls what handlers have begun.
    pub(super) fn go_on(&mut self, waker: &mut Context<'_>) {
        let mut at = 0;
        while let Some(work) = self.works.get_mut(at) {
            let polled = work.future.as_mut().poll(waker);
            self.cx.after_step();
            self.note_step();
            let Poll::Ready(ended) = polled else {
                at += 1;
                continue;
            };
            let work = self.works.remove(at);
            if let Some(closed) = &work.closes {
                self.known.borrow_mut().closing.retain(|id| id != closed);
            }
            self.ended(work.place.as_ref(), work.number, ended, work.pasted);
            self.cx.shared.borrow_mut().redraw_soon();
            if let Some(watch) = work.watch
                && self.advice.waits_for(&watch)
            {
                self.is_stale = true;
                let now = self.newest();
                let advice = self.advice.late(&watch, now.as_deref());
                self.advise(advice);
            }
        }
    }

    /// Marks the work that the last message of the user began.
    pub(super) fn follow_last(&mut self, message: &Value) {
        let place = self.works.len().checked_sub(1);
        let id = text(message, "id");
        let Some(last) = place.and_then(|at| self.works.get_mut(at)) else {
            return;
        };
        if last.number != self.known.borrow().runs.last_number() {
            return;
        }
        if text(message, "type") == "dismiss" {
            last.closes = Some(id.to_owned());
            self.known.borrow_mut().closing.push(id.to_owned());
        }
        last.pressed = pressed(message);
        last.watch = self.advice.watch(message);
    }

    /// Whether what a held key does is still being done from the time before.
    pub(super) fn is_at_work(&self, message: &Value) -> bool {
        let pressed = pressed(message);
        self.works
            .iter()
            .any(|work| work.pressed.is_some() && work.pressed == pressed)
    }
}

/// Says which button, shortcut or field with Enter it is; nothing for another message.
fn pressed(message: &Value) -> Option<String> {
    let is_press = matches!(text(message, "type"), "press" | "shortcut" | "submit");
    is_press.then(|| format!("{} {}", text(message, "id"), text(message, "name")))
}
