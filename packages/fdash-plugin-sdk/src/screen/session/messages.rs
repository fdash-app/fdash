//! What a session does with each message of the user interface.
use std::any::Any;
use std::rc::Rc;

use serde_json::Value;

use super::{Due, Job, PlanState, Session, viewed};
use crate::screen::drawing::{Drawing, is_input, place_of, text, typed_in};
use crate::screen::file::File;
use crate::screen::work::AnyWork;

impl Session {
    pub(super) fn handle(&mut self, message: &Value) {
        let shared = Rc::clone(&self.cx.shared);
        let listeners = Rc::clone(&self.cx.listeners);
        match text(message, "type") {
            "repeat" => {
                self.is_asked = true;
                viewed::ask_again(&mut shared.borrow_mut());
            }
            "around" => shared.borrow().viewer.heard(message),
            "answer" => {
                let mut shared = shared.borrow_mut();
                shared.calls.answered(message);
                // Whoever waits for it goes on in a moment, and may change something.
                shared.redraw_soon();
                // Such as the number of a task: were it lost, the task would be started again.
                shared.timers.once(0, Due::Answer);
            }
            "job" => {
                let Some(job) = message.get("job").and_then(Job::told) else {
                    return;
                };
                self.heard(job);
            }
            "files" => {
                let files = message.get("files").and_then(Value::as_array);
                let files = files.into_iter().flatten().filter_map(File::told);
                let files: Vec<_> = files.collect();
                let all = listeners.borrow().files.clone();
                for listener in all {
                    let files = files.clone();
                    self.known.borrow_mut().runs.go_on(u64::MAX);
                    self.tell(Box::new(move |state| listener(state, files)));
                }
            }
            "plan" => {
                let Some(now) = PlanState::told(text(message, "state")) else {
                    return;
                };
                let all = listeners.borrow().plans.clone();
                for listener in all {
                    let plan = text(message, "planId").to_owned();
                    self.tell(Box::new(move |state| listener(state, plan, now)));
                }
            }
            "settings" => {
                let all = listeners.borrow().settings.clone();
                for listener in all {
                    self.tell(Box::new(move |state| listener(state)));
                }
            }
            "locale" => text(message, "locale").clone_into(&mut shared.borrow_mut().locale),
            "textView" => {
                let number = message.get("view").and_then(Value::as_u64);
                let views = self.drawn.iter().flat_map(|drawing| &drawing.views);
                for (view, _, _) in views.filter(|(_, known, _)| Some(*known) == number) {
                    view.hear(message);
                }
            }
            "rows" => self.known.borrow_mut().shown(message),
            "cursor" | "open" | "dismiss" | "select" | "collapse" | "sort" | "change"
            | "submit" | "press" | "shortcut" | "edit" | "paste" => self.by_user(message),
            // A newer fdash may tell more.
            _ => {}
        }
    }

    pub(super) fn heard(&mut self, job: Job) {
        {
            let mut shared = self.cx.shared.borrow_mut();
            shared.jobs.heard(job.clone());
            shared.calls.wake();
        }
        let all = self.cx.listeners.borrow().jobs.clone();
        for listener in all {
            let job = job.clone();
            self.tell(Box::new(move |state| listener(state, job)));
        }
    }

    /// Looks at a drawing made after the message before: that one may have enabled the button pressed now, or put another element at its
    /// place.
    fn by_user(&mut self, message: &Value) {
        let (kind, id) = (text(message, "type"), text(message, "id"));
        let seen = message.get("seen").and_then(Value::as_u64);
        let seen = seen.unwrap_or_default();
        self.known.borrow_mut().runs.saw(seen);
        self.advice.done(message);
        let Some(mut drawing) = self.newest() else {
            return;
        };
        let told = self.told.drawing.clone();
        if self.ages.is_for_file_before(message, &drawing) {
            // The place is about the next file by now.
            if self.ages.is_news(message) {
                let mut known = self.known.borrow_mut();
                known
                    .runs
                    .refuse(None, seen, typed_in(message, Some(&drawing)));
            }
            return;
        }
        // The keyboard says a held key again. It counts only for what is there and does nothing else yet, and nobody has to hear of it.
        let is_held = message.get("held").is_some();
        if is_held && self.is_at_work(message) {
            return;
        }
        let is_repeated = self.ages.is_repeated(message);
        if self.ages.is_another(message, told.as_deref(), &drawing) {
            if !is_input(kind) || is_repeated || is_held {
                return;
            }
            let place = place_of(message, &drawing);
            let is_busy = |place| self.known.borrow_mut().runs.is_busy(place);
            if place.as_ref().is_some_and(is_busy) {
                return;
            }
            // What was typed for another field must not stand in this one.
            let is_same = kind != "change" && drawing.is_relabelled(id, told.as_deref());
            let place = place.filter(|_| is_same);
            self.known
                .borrow_mut()
                .runs
                .refuse(place, seen, typed_in(message, told.as_deref()));
            let advice = self.advice.relabelled(id, told.as_deref(), &drawing);
            self.advise(advice);
            return;
        }
        if kind == "sort" {
            self.known.borrow_mut().sorted(message);
            return;
        }
        if kind == "press" && !is_in_view(&drawing, message) {
            let row = (id.to_owned(), text(message, "row").to_owned());
            self.known.borrow_mut().wanted = Some(row);
            self.is_stale = true;
            let Some(again) = self.newest() else { return };
            drawing = again;
        }
        let place = place_of(message, &drawing);
        let Some(listener) = drawing.listener_of(message) else {
            // The user interface sends nothing for what it shows as disabled, so the user saw it otherwise.
            let was_there = told
                .as_ref()
                .is_some_and(|told| told.listener_of(message).is_some());
            if is_input(kind) && was_there && !is_repeated && !is_held {
                let mut known = self.known.borrow_mut();
                known
                    .runs
                    .refuse(place, seen, typed_in(message, told.as_deref()));
            }
            return;
        };
        if is_repeated && kind != "press" {
            return;
        }
        self.run(place, seen, |state| listener(state, message));
        self.follow_last(message);
        if matches!(kind, "press" | "open") {
            self.ages.pressed(message, self.told.version);
        }
    }

    /// What the user did. While the handler of a button works a second press of it does nothing.
    fn run(
        &mut self,
        place: Option<super::Place>,
        seen: u64,
        handler: impl FnOnce(&mut dyn Any) -> AnyWork,
    ) {
        {
            let mut known = self.known.borrow_mut();
            if place
                .as_ref()
                .is_some_and(|place| known.runs.is_busy(place))
            {
                return;
            }
            known.runs.go_on(seen);
        }
        self.run_aside(place, handler);
    }
}

/// Whether the drawing has the buttons of the row that was pressed; also when no row was.
fn is_in_view(drawing: &Drawing, message: &Value) -> bool {
    let Some(row) = message.get("row") else {
        return true;
    };
    let table = drawing.rows_of(text(message, "id"));
    table.is_none_or(|table| table.rows.iter().any(|one| one.get("key") == Some(row)))
}
