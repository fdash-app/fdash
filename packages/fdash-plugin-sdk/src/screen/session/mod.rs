//! One opened screen: runs the author's code, draws its view after everything that happened and tells what changed.
mod ages;
mod calls;
mod jobs;
mod kept;
mod key_names;
mod listeners;
mod messages;
mod newest;
mod open_files;
mod runs;
mod session_work;
mod shared;
mod size;
mod timers;
mod told;
mod watch;

use std::rc::Rc;
use std::task::Context;

use serde_json::Value;

pub(crate) use jobs::cancel;
pub use jobs::{Job, Progress, Task, TaskStatus};
pub(crate) use kept::Kept;
pub use key_names::About;
pub(crate) use key_names::KeyNames;
pub(crate) use listeners::Listeners;
pub use listeners::PlanState;
use open_files::end_files;
pub(crate) use open_files::{Open, listen, stop_listening};
pub(crate) use runs::{Place, Runs};
pub(crate) use shared::{Aside, Shared, SharedCell, call, drawn_after};
pub(crate) use timers::Due;

use self::ages::Ages;
use self::session_work::AtWork;
use self::told::Told;
use self::watch::Advice;
use super::definition::Screen;
use super::drawing::{Drawing, KnownCell};
use super::erased::{self, AnyCx, AnyScreen};
use super::error::{Error, Result};
use super::host::Host;
use super::work::LocalFuture;
use crate::log::LogLevel;

/// What a plugin tells by itself (progress) is gathered for so long; an answer to the user never waits.
pub(crate) const GATHER_MS: u64 = 30;
const SAVE_AFTER_MS: u64 = 300;

/// Whoever runs it hands on the messages, polls the work and says how much time has passed.
pub(crate) struct Session {
    cx: AnyCx,
    known: KnownCell,
    opening: Option<LocalFuture<Result<Box<dyn AnyScreen>>>>,
    works: Vec<AtWork>,
    /// What goes on beside them, such as the wait for news of a file.
    beside: Vec<LocalFuture<()>>,
    /// The newest drawing.
    drawn: Option<Rc<Drawing>>,
    told: Told,
    ages: Ages,
    advice: Advice,
    is_stale: bool,
    /// The last view failed, so its state is no good to begin with.
    is_view_broken: bool,
    /// The user interface lost something and wants all of it.
    is_asked: bool,
    heard: u64,
    failed: Option<Error>,
    is_closed: bool,
}

impl Session {
    /// `opening`: `ScreenOpening` of the contracts.
    pub fn open<S: Screen>(host: Host, opening: &Value) -> Self {
        let cx = AnyCx::new(Shared::new(host, opening));
        let opening = erased::opening::<S>(cx.clone());
        Self::new(cx, opening)
    }

    fn new(cx: AnyCx, opening: LocalFuture<Result<Box<dyn AnyScreen>>>) -> Self {
        Self {
            opening: Some(opening),
            cx,
            known: KnownCell::default(),
            works: vec![],
            beside: vec![],
            drawn: None,
            told: Told::default(),
            ages: Ages::default(),
            advice: Advice::default(),
            is_stale: true,
            is_view_broken: false,
            is_asked: false,
            heard: 0,
            failed: None,
            is_closed: false,
        }
    }

    /// Why the screen cannot go on: it could not be opened, or its first view failed.
    pub fn failed(&self) -> Option<&Error> {
        self.failed.as_ref()
    }

    pub fn receive(&mut self, messages: &[Value]) {
        if self.is_closed {
            return;
        }
        for message in messages {
            let n = message.get("n").and_then(Value::as_u64);
            self.heard = n.unwrap_or(self.heard);
            self.handle(message);
            self.is_stale = true;
        }
        let before = self.told.drawing.clone();
        self.draw();
        let now = self.told.drawing.as_deref();
        let advice = self.advice.typed(messages, before.as_deref(), now);
        self.advise(advice);
        for work in &mut self.works {
            work.answer_is_drawn(now);
        }
    }

    /// Lets everything go on that can: opening, and what handlers have begun.
    pub fn work(&mut self, waker: &mut Context<'_>) {
        if let Some(opening) = &mut self.opening
            && let std::task::Poll::Ready(opened) = opening.as_mut().poll(waker)
        {
            self.opening = None;
            self.opened(opened);
        }
        self.answered_aside();
        self.tell_early();
        loop {
            self.go_on_beside(waker);
            self.go_on(waker);
            // Work may have begun more.
            if self.cx.shared.borrow().begun.is_empty() {
                break;
            }
        }
    }

    /// The answers to what no handler waits for.
    fn answered_aside(&mut self) {
        let answered = self.cx.shared.borrow_mut().answered_aside();
        for (aside, answer) in answered {
            match (aside, answer) {
                (Aside::SaveState, Err(error)) => {
                    self.log(LogLevel::Warn, "The state was not saved", &error);
                }
                (Aside::SaveState, Ok(_)) => {}
                (Aside::Follow(id), answer) => {
                    let is_known = self.cx.shared.borrow().jobs.is_known(&id);
                    match answer.ok().as_ref().and_then(Job::told) {
                        Some(job) if !is_known => self.heard(job),
                        Some(_) => {}
                        None => {
                            let mut shared = self.cx.shared.borrow_mut();
                            shared.jobs.is_gone(&id);
                            shared.calls.wake();
                        }
                    }
                }
            }
        }
    }

    fn opened(&mut self, opened: Result<Box<dyn AnyScreen>>) {
        match opened {
            Ok(state) => {
                self.cx.begin(state);
                self.tell_early();
                self.is_stale = true;
                self.draw();
            }
            Err(error) => {
                self.log(LogLevel::Error, "The screen could not be opened", &error);
                self.fail(error);
            }
        }
    }

    fn fail(&mut self, error: Error) {
        self.close();
        self.failed = Some(error);
    }

    pub fn close(&mut self) {
        if std::mem::replace(&mut self.is_closed, true) {
            return;
        }
        self.cx.end();
        self.opening = None;
        self.works.clear();
        self.beside.clear();
        end_files(&self.cx.shared);
        self.drawn = None;
        self.told.drawing = None;
    }

    /// How long nothing happens without a message.
    pub fn wait(&self) -> Option<u64> {
        let wait = self.cx.shared.borrow().timers.wait();
        wait.filter(|_| !self.is_closed)
    }

    /// The next thing that is due within `ms`, and how much later that is. It is done at once.
    pub fn next_due(&mut self, ms: u64) -> Option<u64> {
        if self.is_closed {
            return None;
        }
        let (passed, due) = {
            let mut shared = self.cx.shared.borrow_mut();
            shared.timers.next_within(ms)?
        };
        match due {
            Due::Draw | Due::Call => {
                self.is_stale = true;
                self.draw();
            }
            Due::Answer | Due::Save => self.save(),
            Due::Own(timer) => {
                let run = self.cx.listeners.borrow_mut().take_timer(timer);
                if let Some(run) = run {
                    self.tell(run);
                }
                self.is_stale = true;
                self.draw();
            }
        }
        Some(passed)
    }

    /// Time in which nothing was due.
    pub fn pass(&mut self, ms: u64) {
        self.cx.shared.borrow_mut().timers.pass(ms);
    }

    /// Does what is due within `ms`, and lets them pass.
    pub fn advance(&mut self, ms: u64) {
        let mut left = ms;
        while let Some(passed) = self.next_due(left) {
            left = left.saturating_sub(passed);
        }
        self.pass(left);
    }

    pub fn has_work(&self) -> bool {
        self.opening.is_some() || !self.works.is_empty()
    }

    /// Whether some of it waits for the store or the settings.
    pub fn waits_for_host(&self) -> bool {
        self.cx.shared.borrow().host_calls > 0
    }

    fn draw(&mut self) {
        self.is_stale = true;
        let next = self.newest();
        if self.is_closed {
            return;
        }
        let mut shared = self.cx.shared.borrow_mut();
        let told = self.told.draw(
            next,
            self.heard,
            self.is_asked,
            &mut shared.calls,
            &mut self.ages,
        );
        let host = shared.host.clone();
        drop(shared);
        for update in told.updates {
            host.update(update);
        }
        if let Some(problem) = &told.problem {
            self.log(LogLevel::Error, "The screen could not be shown", problem);
        }
        match told.drawing {
            Err(problem) => return self.fail(problem),
            Ok(None) => return,
            Ok(Some(drawing)) => self.drawn = Some(drawing),
        }
        self.is_asked = false;
        self.advise(told.advice);
        self.forget_gone();
        let mut shared = self.cx.shared.borrow_mut();
        shared.timers.once(SAVE_AFTER_MS, Due::Save);
        // More than one update takes: the rest goes at once.
        if shared.calls.has_open() {
            shared.timers.once(0, Due::Call);
        }
    }

    /// What comes back after it was gone is a new one.
    fn forget_gone(&mut self) {
        let Some(drawing) = &self.drawn else { return };
        let mut known = self.known.borrow_mut();
        known.wanted = None;
        known.keep_only(|id| drawing.has(id));
        known.runs.keep_only(|id| drawing.identity_of(id));
    }

    fn save(&mut self) {
        if self.is_view_broken {
            return;
        }
        let problem = self.cx.save().err();
        let before = self.known.borrow().problem.clone();
        if let Some(problem) = problem.as_ref().filter(|_| before.is_none()) {
            self.log(LogLevel::Error, "The state was not saved", problem);
        }
        let problem = problem.map(|problem| problem.message().to_owned());
        if problem != before {
            self.known.borrow_mut().problem = problem;
            self.draw();
        }
    }

    fn advise(&self, advice: Option<String>) {
        if let Some(advice) = advice {
            self.write(LogLevel::Warn, &advice);
        }
    }

    fn log(&self, level: LogLevel, what: &str, error: &Error) {
        self.write(level, &format!("{what}: {error}"));
    }

    fn write(&self, level: LogLevel, text: &str) {
        let host = self.cx.shared.borrow().host.clone();
        host.log(level, text);
    }
}
