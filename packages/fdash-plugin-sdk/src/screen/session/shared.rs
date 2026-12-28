//! What the parts of a session share, whatever the state of the screen is. One thread runs all of it.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::Poll;

use serde_json::{Map, Value};

use super::GATHER_MS;
use super::calls::Calls;
use super::jobs::Jobs;
use super::kept::Kept;
use super::timers::{Due, Timers};
use crate::OpenFile;
use crate::log::LogLevel;
use crate::screen::error::{Error, Result};
use crate::screen::file::File;
use crate::screen::work::LocalFuture;
use crate::types::VfsPath;

/// What a session needs of the process it runs in. Each call begins at once; what it answers comes later.
pub(crate) trait Host {
    fn get(&self, key: &str) -> LocalFuture<Result<Option<Value>>>;
    fn set(&self, key: &str, value: Value) -> LocalFuture<Result>;
    fn delete(&self, key: &str) -> LocalFuture<Result>;
    fn list(&self, prefix: Option<&str>) -> LocalFuture<Result<Vec<String>>>;
    fn settings(&self) -> LocalFuture<Result<Value>>;
    fn save_settings(&self, values: Value) -> LocalFuture<Result<Value>>;
    fn open_file(&self, path: VfsPath) -> LocalFuture<Result<OpenFile>>;
    fn log(&self, level: LogLevel, text: &str);
    fn update(&self, update: Value);
}

/// Calls whose answer nobody waits for in a handler.
pub(crate) enum Aside {
    SaveState,
    /// A task of an earlier opening, by its job.
    Follow(String),
}

pub(crate) struct Shared {
    pub host: Rc<dyn Host>,
    pub calls: Calls,
    /// How many calls of the host are out.
    pub host_calls: usize,
    pub asides: BTreeMap<u64, Aside>,
    pub jobs: Jobs,
    pub timers: Timers,
    pub files: Option<Vec<File>>,
    pub locale: String,
    pub saved: Kept,
    pub remembered: Kept,
}

pub(crate) type SharedCell = Rc<RefCell<Shared>>;

impl Shared {
    /// `opening`: `ScreenOpening` of the contracts.
    pub fn new(host: Rc<dyn Host>, opening: &Value) -> SharedCell {
        let of = |name: &str| opening.get(name).cloned().unwrap_or_default();
        let files = opening.get("files").and_then(Value::as_array);
        Rc::new(RefCell::new(Self {
            host,
            calls: Calls::default(),
            host_calls: 0,
            asides: BTreeMap::new(),
            jobs: Jobs::default(),
            timers: Timers::default(),
            files: files.map(|files| files.iter().filter_map(File::told).collect()),
            locale: of("locale").as_str().unwrap_or("en").to_owned(),
            saved: Kept::new("The saved state of a screen", of("state")),
            // A fdash that remembers nothing yet says nothing here.
            remembered: Kept::new("What is remembered of a screen", of("remembered")),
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

    /// The answers to what nobody waits for.
    pub fn answered_aside(&mut self) -> Vec<(Aside, Result<Value>)> {
        let calls: Vec<u64> = self.asides.keys().copied().collect();
        let mut answered = vec![];
        for call in calls {
            if let Some(answer) = self.calls.take_answer(call)
                && let Some(aside) = self.asides.remove(&call)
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
pub(crate) async fn drawn_after<T>(
    shared: &SharedCell,
    answer: LocalFuture<Result<T, Error>>,
) -> Result<T> {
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
