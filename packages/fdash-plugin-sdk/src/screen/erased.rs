//! A screen without its type: what runs it is made once for all screens of a plugin, and only thin shells know the type.
use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::context::{Cx, Timer};
use super::definition::{Run, Screen, Shortcuts};
use super::error::Result;
use super::session::{Aside, Due, Job, Listeners, SharedCell};
use super::ui::{Area, Parts, PartsOf};
use super::wire::object;
use super::work::{AnyWork, Handled, Hears, LocalFuture, Once};

/// Marks what is written for the screen `S` and holds nothing of it.
pub(crate) type Of<S> = PhantomData<fn(&mut S)>;

/// The state of a screen, whatever its type.
pub(crate) trait AnyScreen: Any {
    fn draw(&self, to: Parts) -> Parts;
    fn keys(&self) -> Vec<(String, Run)>;
    fn saved(&self) -> Result<Value>;
    fn liked(&self) -> Result<Value>;
}

impl<S: Screen> AnyScreen for S {
    fn draw(&self, to: Parts) -> Parts {
        let mut ui = Area::new(PartsOf::new(to));
        self.view(&mut ui);
        ui.parts().into_any()
    }

    fn keys(&self) -> Vec<(String, Run)> {
        let mut keys = Shortcuts::new();
        self.shortcuts(&mut keys);
        keys.all
    }

    fn saved(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.saved_state())?)
    }

    fn liked(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.remember())?)
    }
}

/// Hands a state to who knows its type. A session has only the one, so it always is that.
pub(crate) fn typed<S: 'static>(
    state: &mut dyn Any,
    run: impl FnOnce(&mut S) -> AnyWork,
) -> AnyWork {
    state.downcast_mut().map_or(AnyWork::Nothing, run)
}

/// A handler of the author without the type of its screen.
pub(crate) fn hears<S: 'static, T: 'static, R: Handled<S>>(
    handler: impl Fn(&mut S, T) -> R + 'static,
) -> Hears<T> {
    Rc::new(move |state, what| typed(state, |state| handler(state, what).into_work().0))
}

/// Begins a screen of the type `S`.
pub(crate) fn opening<S: Screen>(cx: AnyCx) -> LocalFuture<Result<Box<dyn AnyScreen>>> {
    let opened = S::open(Cx::of(cx));
    Box::pin(async move { Ok(Box::new(opened.await?) as Box<dyn AnyScreen>) })
}

/// What a [`Cx`] is.
#[derive(Clone)]
pub(crate) struct AnyCx {
    /// Nothing until `open` has ended, and after the screen was closed.
    pub state: Rc<RefCell<Option<Box<dyn AnyScreen>>>>,
    pub shared: SharedCell,
    pub listeners: Rc<RefCell<Listeners>>,
}

impl AnyCx {
    pub fn new(shared: SharedCell) -> Self {
        Self {
            state: Rc::default(),
            shared,
            listeners: Rc::default(),
        }
    }

    pub fn begin(&self, state: Box<dyn AnyScreen>) {
        self.state.replace(Some(state));
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().is_some()
    }

    /// Runs a handler, once there is a state.
    pub fn change(&self, change: impl FnOnce(&mut dyn Any) -> AnyWork) -> Option<AnyWork> {
        let mut state = self.state.borrow_mut();
        state.as_mut().map(|state| change(state.as_mut()))
    }

    /// Reads and changes the state; the view is drawn after it.
    #[expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a mistake of the author that no user can put right; the README says where it may stand"
    )]
    pub fn update(&self, change: &mut dyn FnMut(&mut dyn Any)) {
        self.shared.borrow_mut().redraw_soon();
        let Ok(mut state) = self.state.try_borrow_mut() else {
            panic!(
                "cx.update stands in another cx.update or in a handler, which has the state already"
            );
        };
        let state = state.as_mut();
        change(
            state
                .expect("cx.update stands in `open`, which answers the state")
                .as_mut(),
        );
    }

    /// Tells what this tab keeps for the next time, when it is another one than before.
    pub fn save(&self) {
        let state = self.state.borrow();
        let Some(state) = state.as_ref() else { return };
        let mut shared = self.shared.borrow_mut();
        if let Some(changed) = shared.saved.changed(state.saved()) {
            // `null` is a state too.
            let says = Map::from_iter([("state".to_owned(), changed.all.clone())]);
            match shared.ask("saveState", says) {
                Ok(call) => shared.asides.push((call, Aside::SaveState(changed))),
                Err(problem) => shared.saved.refuse(changed, &problem),
            }
        }
    }

    /// Tells what fdash remembers of the screen, when it is another one than before: only what changed, and all names there are, as fdash
    /// drops the others. It goes out with the drawing that comes next.
    pub fn remember(&self) {
        let state = self.state.borrow();
        let Some(state) = state.as_ref() else { return };
        let mut shared = self.shared.borrow_mut();
        if let Some(changed) = shared.remembered.changed(state.liked()) {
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
    }

    pub fn later(&self, ms: u64, run: Once) -> Timer {
        let mut listeners = self.listeners.borrow_mut();
        listeners.last_timer += 1;
        let number = listeners.last_timer;
        listeners.timers.push((number, run));
        let mut shared = self.shared.borrow_mut();
        shared.timers.once(ms, Due::Own(number));
        Timer::new(&self.shared, number)
    }

    pub fn on_job(&self, listener: Hears<Job>) {
        let jobs = self.shared.borrow().jobs.all();
        let mut listeners = self.listeners.borrow_mut();
        for job in jobs {
            let listener = Rc::clone(&listener);
            let run = move |state: &mut dyn Any| listener(state, job);
            listeners.early.push(Box::new(run));
        }
        listeners.jobs.push(listener);
        self.shared.borrow_mut().redraw_soon();
    }

    pub fn end(&self) {
        let listeners = std::mem::take(&mut *self.listeners.borrow_mut());
        if let Some(mut state) = self.state.take() {
            for listener in listeners.close {
                listener(state.as_mut());
            }
        }
    }
}
