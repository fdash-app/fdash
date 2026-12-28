//! Tells fdash what it has to keep for the tab and to remember of a screen.
use serde_json::{Map, Value, json};

use super::kept::{Kept, Work};
use super::shared::{Aside, Shared};
use crate::log::LogLevel;
use crate::screen::error::Result;
use crate::screen::wire::object;

/// `now`: what `fn saved_state` of the screen answers, `None` without one. Then nothing goes out, as that would replace what is saved.
pub(crate) fn save(shared: &mut Shared, now: Result<Option<Value>>) {
    let Some(now) = now.transpose() else {
        if shared.saved.work.is_some() {
            shared.mistake("The state is not saved: `open` reads `cx.saved_state()`, but the screen has no `fn saved_state` that answers it, such as `&self.saved`");
        }
        return;
    };
    match shared.saved.work {
        Some(work) => (work.tell)(shared, now),
        None if matches!(now, Ok(Value::Null)) => {}
        None => shared.mistake("The state is not saved: `fn saved_state` answers it, but `open` does not read it. Begin with `cx.saved_state()` there"),
    }
}

/// `now`: what `fn remember` of the screen answers. With a mistake of the author nothing goes out, as that would replace what the user has.
pub(crate) fn remember(shared: &mut Shared, now: Result<Value>) {
    match shared.remembered.work {
        Some(work) => (work.tell)(shared, now),
        None if matches!(now, Ok(Value::Null)) => {}
        None => shared.mistake("Nothing is remembered: `fn remember` answers values, but `open` does not read them. Begin with `cx.remembered()` there"),
    }
}

/// For `cx.saved_state()`.
pub(crate) const SAVED: Work = Work {
    tell: tell_saved,
    refuse: Kept::refuse,
};

/// For `cx.remembered()`.
pub(crate) const REMEMBERED: Work = Work {
    tell: tell_remembered,
    refuse: Kept::refuse,
};

fn tell_saved(shared: &mut Shared, now: Result<Value>) {
    if let Some(changed) = shared.saved.changed(now) {
        // `null` is a state too.
        let says = Map::from_iter([("state".to_owned(), changed.all.clone())]);
        match shared.ask("saveState", says) {
            Ok(call) => shared.asides.push((call, Aside::SaveState(changed))),
            Err(problem) => shared.saved.refuse(changed, &problem),
        }
    }
}

/// Only what changed goes out, and all names there are, as fdash drops the others.
fn tell_remembered(shared: &mut Shared, now: Result<Value>) {
    match &now {
        Ok(Value::Object(_)) | Err(_) => {}
        Ok(Value::Null) => {
            return shared.mistake("Nothing is remembered: `open` reads `cx.remembered()`, but the screen has no `fn remember` that answers it, such as `&self.look`");
        }
        Ok(_) => {
            return shared.mistake("Nothing is remembered: `fn remember` has to answer a struct whose fields have names, such as `&self.look`");
        }
    }
    let Some(changed) = shared.remembered.changed(now) else {
        return;
    };
    let names = changed.all.as_object().into_iter().flatten();
    let names: Vec<_> = names.map(|(name, _)| name.as_str()).collect();
    let says = object(vec![
        ("values", changed.fields.clone().into()),
        ("names", json!(names)),
    ]);
    match shared.calls.ask("remember", says) {
        Ok(call) => shared.asides.push((call, Aside::Remember(changed))),
        Err(problem) => shared.remembered.refuse(changed, &problem),
    }
}

impl Shared {
    /// Says once what the author has to put right.
    pub fn mistake(&mut self, mistake: &'static str) {
        if !self.mistakes.contains(&mistake) {
            self.mistakes.push(mistake);
            self.host.log(LogLevel::Warn, mistake);
        }
    }
}
