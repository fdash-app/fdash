//! A screen without its type: what runs it is made once for all screens of a plugin, and only thin shells know the type.
use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use serde_json::Value;

use super::context::{Cx, Timer};
use super::definition::{Keys, Screen, Shortcuts};
use super::error::Result;
use super::kept_json::keeping;
use super::session::{Due, Job, Listeners, SharedCell, remember, save};
use super::ui::{Area, Parts, PartsOf};
use super::work::{AnyWork, Handled, Hears, LocalFuture, Once};

/// Marks what is written for the screen `S` and holds nothing of it.
pub(crate) type Of<S> = PhantomData<fn(&mut S)>;

/// The state of a screen, whatever its type.
pub(crate) trait AnyScreen: Any {
    fn draw(&self, to: Parts) -> Parts;
    fn keys(&self) -> Vec<Keys>;
    /// `None`: the screen has no `fn saved_state`.
    fn saved(&self) -> Result<Option<Value>>;
    fn liked(&self) -> Result<Value>;
}

impl<S: Screen> AnyScreen for S {
    fn draw(&self, to: Parts) -> Parts {
        let mut ui = Area::new(PartsOf::new(to));
        self.view(&mut ui);
        ui.parts().into_any()
    }

    fn keys(&self) -> Vec<Keys> {
        let mut keys = Shortcuts::new();
        self.shortcuts(&mut keys);
        keys.all
    }

    fn saved(&self) -> Result<Option<Value>> {
        // With the call: the author may write the states to JSON in it.
        keeping(|| {
            let state = self.saved_state();
            // That of `Screen` answers `()`, which takes no room, unlike a `None` of the author.
            let is_missing = size_of_val(&state) == 0;
            let now = serde_json::to_value(&state)?;
            Ok((!is_missing || !now.is_null()).then_some(now))
        })
    }

    fn liked(&self) -> Result<Value> {
        Ok(keeping(|| serde_json::to_value(self.remember()))?)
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
        // A step in `open` was before there was a state.
        self.shared.borrow_mut().saved.is_new = false;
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
        // What this changes is about the new file already.
        self.after_step();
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
        let now = state.saved();
        save(&mut self.shared.borrow_mut(), now);
    }

    /// Tells what fdash remembers of the screen, when it is another one than before. It goes out with the drawing that comes next.
    pub fn remember(&self) {
        let state = self.state.borrow();
        let Some(state) = state.as_ref() else { return };
        // Before the borrow: what the author writes there may ask `cx` for something.
        let now = state.liked();
        remember(&mut self.shared.borrow_mut(), now);
    }

    /// Right after a step of a viewer, before the plugin changes anything: the screen saves what began anew then.
    pub fn after_step(&self) {
        if !self.shared.borrow().saved.is_new {
            return;
        }
        let Ok(state) = self.state.try_borrow() else {
            return;
        };
        if let Some(Ok(saved)) = state.as_ref().map(|state| state.saved()) {
            let mut shared = self.shared.borrow_mut();
            // Without `fn saved_state` there is nothing to compare; `save` says that it is missing.
            let Some(saved) = saved else {
                shared.saved.is_new = false;
                return;
            };
            if !shared.saved.is_beginning(saved) {
                shared.mistake("A viewer went to another file, but `fn saved_state` still answers what is about the one before, so that is not saved. Answer the States that `cx.saved_state()` gave in `open`");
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
