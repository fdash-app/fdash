//! What the parts of a session share, whatever the state of the screen is. One thread runs all of it.
use std::cell::RefCell;
use std::future::poll_fn;
use std::rc::{Rc, Weak};
use std::task::Poll;

use serde_json::{Map, Value};

use super::GATHER_MS;
use super::calls::{Calls, take_out};
use super::jobs::Jobs;
use super::kept::{Changed, Kept};
use super::open_files::OpenFiles;
use super::timers::{Due, Timers};
use super::viewed::OfViewer;
use crate::screen::error::Result;
use crate::screen::file::File;
use crate::screen::host::Host;
use crate::screen::text_view::Arrival;
use crate::screen::work::{LocalFuture, Once};

/// Calls whose answer nobody waits for in a handler.
pub(crate) enum Aside {
    SaveState(Changed),
    Remember(Changed),
    /// The one that `open` asked for.
    Focus,
    /// A task of an earlier opening, by its job.
    Follow(String),
    /// What fdash has to know, by the name of the call.
    Told(&'static str),
    /// Something was done with a view of a text; who waits for it.
    Text(Option<Rc<Arrival>>),
}

pub(crate) struct Shared {
    pub host: Host,
    pub calls: Calls,
    /// How many calls of the host are out.
    pub host_calls: usize,
    pub asides: Vec<(u64, Aside)>,
    /// The ways to a line that somebody waits for, also those fdash has not heard of.
    text_ways: Vec<Weak<Arrival>>,
    pub jobs: Jobs,
    pub timers: Timers,
    pub files: Option<Vec<File>>,
    pub open_files: OpenFiles,
    pub viewer: OfViewer,
    /// The work that is polled takes a step to another file: its button takes the next one too, before the first is done.
    pub is_step: bool,
    /// The next drawing is about another file.
    pub has_stepped: bool,
    /// What the session goes on with beside the handlers, in this order.
    pub begun: Vec<LocalFuture<()>>,
    /// What listeners have to hear of it.
    pub news: Vec<Once>,
    pub locale: String,
    pub saved: Kept,
    pub remembered: Kept,
    /// What the author was told already.
    pub mistakes: Vec<&'static str>,
    /// The field that `open` puts the focus into; it is there with the first drawing.
    pub first_focus: Option<String>,
}

pub(crate) type SharedCell = Rc<RefCell<Shared>>;

impl Shared {
    /// `opening`: `ScreenOpening` of the contracts.
    pub fn new(host: Host, opening: &Value) -> SharedCell {
        let of = |name: &str| opening.get(name).cloned().unwrap_or_default();
        let files = opening.get("files").and_then(Value::as_array);
        Rc::new(RefCell::new(Self {
            host,
            calls: Calls::default(),
            host_calls: 0,
            asides: vec![],
            text_ways: vec![],
            jobs: Jobs::default(),
            timers: Timers::default(),
            files: files.map(|files| files.iter().filter_map(File::told).collect()),
            open_files: OpenFiles::default(),
            viewer: OfViewer::of(opening),
            is_step: false,
            has_stepped: false,
            begun: vec![],
            news: vec![],
            locale: of("locale").as_str().unwrap_or("en").to_owned(),
            saved: Kept::new("The saved state of a screen", of("state")),
            remembered: Kept::new("What is remembered of a screen", of("remembered")),
            mistakes: vec![],
            first_focus: None,
        }))
    }

    /// Something may have changed that nobody is told of at once.
    pub fn redraw_soon(&mut self) {
        self.timers.once(GATHER_MS, Due::Draw);
    }

    /// Asks the user interface; the number of the call.
    pub fn ask(&mut self, name: &str, says: Map<String, Value>) -> Result<u64> {
        let call = self.calls.ask(name, says)?;
        self.timers.once(0, Due::Call);
        Ok(call)
    }

    pub fn waits_for_text(&mut self, way: &Rc<Arrival>) {
        self.text_ways.retain(|way| way.strong_count() > 0);
        self.text_ways.push(Rc::downgrade(way));
    }

    /// The viewer went to another file: where the ways through the texts before lead is of no matter any more, and nobody hears of it.
    pub fn leave_texts(&mut self) {
        for way in self.text_ways.drain(..) {
            if let Some(way) = way.upgrade() {
                way.cancel("The viewer went to another file");
            }
        }
    }

    /// Everything that is on the screen was sent. What waits still is for a view that left it.
    pub fn end_unsent_ways(&mut self) {
        self.text_ways.retain(|way| match way.upgrade() {
            Some(way) if !way.is_sent.get() => {
                way.cancel("The screen does not show this text any more");
                false
            }
            way => way.is_some(),
        });
    }

    /// The answers to what nobody waits for.
    pub fn answered_aside(&mut self) -> Vec<(Aside, Result<Value>)> {
        let calls: Vec<u64> = self.asides.iter().map(|(call, _)| *call).collect();
        let mut answered = vec![];
        for call in calls {
            if let Some(answer) = self.calls.take_answer(call)
                && let Some(aside) = take_out(&mut self.asides, call)
            {
                answered.push((aside, answer));
            }
        }
        answered
    }
}

/// Forgets a call when nobody waits for it any more.
struct Asked(SharedCell, u64);

impl Drop for Asked {
    fn drop(&mut self) {
        // Work that is dropped while the session borrows what it shares leaves the answer there; the session ends then.
        if let Ok(mut shared) = self.0.try_borrow_mut() {
            shared.calls.forget(self.1);
        }
    }
}

/// Asks the user interface and waits for its answer. The view is drawn after it, as the work goes on with it.
pub(crate) async fn call(
    shared: &SharedCell,
    name: &str,
    says: Map<String, Value>,
) -> Result<Value> {
    let call = shared.borrow_mut().ask(name, says)?;
    let asked = Asked(Rc::clone(shared), call);
    poll_fn(|context| {
        let mut shared = asked.0.borrow_mut();
        match shared.calls.take_answer(call) {
            Some(answer) => {
                shared.redraw_soon();
                Poll::Ready(answer)
            }
            None => {
                shared.calls.wait(context.waker());
                Poll::Pending
            }
        }
    })
    .await
}

/// Waits for the host; the view is drawn after it.
pub(crate) async fn drawn_after<T, E>(
    shared: &SharedCell,
    answer: LocalFuture<Result<T, E>>,
) -> Result<T, E> {
    shared.borrow_mut().host_calls += 1;
    let out = Out(Rc::clone(shared));
    let answer = answer.await;
    drop(out);
    shared.borrow_mut().redraw_soon();
    answer
}

/// A call of the host is over, also when nobody waits for it any more.
struct Out(SharedCell);

impl Drop for Out {
    fn drop(&mut self) {
        if let Ok(mut shared) = self.0.try_borrow_mut() {
            shared.host_calls = shared.host_calls.saturating_sub(1);
        }
    }
}
