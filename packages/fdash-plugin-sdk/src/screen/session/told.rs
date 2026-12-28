//! What the user interface was told of the screen, and what it is told next.
use std::rc::Rc;

use serde_json::{Map, Value};

use super::ages::Ages;
use super::calls::{Calls, parcels};
use super::newest::not_drawn;
use super::size::{size_of, too_much};
use crate::screen::drawing::Drawing;
use crate::screen::error::Error;

pub(super) struct Told<S> {
    /// The drawing that the user interface has.
    pub drawing: Option<Rc<Drawing<S>>>,
    pub version: u64,
    answered: u64,
    is_too_much: bool,
    has_advised: bool,
}

impl<S> Default for Told<S> {
    fn default() -> Self {
        Self {
            drawing: None,
            version: 0,
            answered: 0,
            is_too_much: false,
            has_advised: false,
        }
    }
}

pub(super) struct Telling<S> {
    pub updates: Vec<Value>,
    /// The drawing told, or why there is none.
    pub drawing: Result<Option<Rc<Drawing<S>>>, Error>,
    /// It is too much for an update; said once until one fits again.
    pub problem: Option<Error>,
    /// For the log.
    pub advice: Option<String>,
}

impl<S: 'static> Told<S> {
    /// Tells what is new in a drawing, or all of it with `is_whole`, with the calls that wait and that everything up to `answers` was
    /// heard. When that is too much, the drawing before stays, with the reason above it.
    pub fn draw(
        &mut self,
        next: Option<Rc<Drawing<S>>>,
        answers: u64,
        is_whole: bool,
        calls: &mut Calls,
        ages: &mut Ages,
    ) -> Telling<S> {
        let mut telling = Telling {
            updates: vec![],
            drawing: Ok(None),
            problem: None,
            advice: None,
        };
        let Some(next) = next else {
            telling.updates = self.tell(answers, Map::new(), calls, ages);
            return telling;
        };
        let known = self.drawing.clone();
        let base = known.as_deref().filter(|_| !is_whole);
        let mut drawing = next;
        let mut changes = drawing.changes_since(base);
        if let Some(problem) = too_much("What changed", &changes) {
            telling.problem = (!self.is_too_much).then(|| problem.clone());
            let Some(before) = &known else {
                telling.drawing = Err(problem);
                return telling;
            };
            drawing = Rc::new(before.below(&not_drawn(problem.message())));
            changes = drawing.changes_since(base);
            if too_much("", &changes).is_some() {
                telling.drawing = Err(problem);
                return telling;
            }
            self.is_too_much = true;
        } else {
            self.is_too_much = false;
        }
        if base.is_none() {
            changes.insert("whole".to_owned(), true.into());
        }
        if !self.has_advised
            && let Some(at) = base.and_then(|before| drawing.moved_since(before))
        {
            self.has_advised = true;
            telling.advice = Some(format!(
                "The parts that {}:{} writes more than once changed their places and have no key, so what the user types in one goes to \
                 another. In a loop write `.key(&id)` before each: `ui.key(&id).column(...)`. A method that is called several times wants \
                 `#[track_caller]` above it: each call is a place of its own then",
                at.file(),
                at.line()
            ));
        }
        self.drawing = Some(Rc::clone(&drawing));
        telling.updates = self.tell(answers, changes, calls, ages);
        telling.drawing = Ok(Some(drawing));
        telling
    }

    fn tell(
        &mut self,
        answers: u64,
        changes: Map<String, Value>,
        calls: &mut Calls,
        ages: &mut Ages,
    ) -> Vec<Value> {
        let calls = calls.take(changes.contains_key("whole"));
        let is_news = !changes.is_empty() || !calls.is_empty() || self.answered < answers;
        if !is_news {
            return vec![];
        }
        self.answered = answers;
        let mut updates = vec![];
        let sent = parcels(size_of(&changes), calls);
        let changes = [changes]
            .into_iter()
            .chain(std::iter::repeat_with(Map::new));
        for (mut update, calls) in changes.zip(sent) {
            self.version += 1;
            if let Some(drawing) = &self.drawing {
                ages.told(drawing, self.version);
            }
            update.insert("version".to_owned(), self.version.into());
            update.insert("answers".to_owned(), answers.into());
            if !calls.is_empty() {
                update.insert("calls".to_owned(), calls.into());
            }
            updates.push(update.into());
        }
        updates
    }
}
