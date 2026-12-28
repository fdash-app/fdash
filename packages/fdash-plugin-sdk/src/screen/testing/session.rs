//! A session whose clock only goes on when a test says so.
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Wake, Waker};

use serde_json::{Value, json};

use super::host::TestHost;
use crate::screen::definition::Screen;
use crate::screen::drawing::text;
use crate::screen::erased::Of;
use crate::screen::error::Error;
use crate::screen::session::Session;

pub(crate) struct TestSession<S: Screen> {
    of: Of<S>,
    pub host: TestHost,
    session: Session,
    messages: u64,
}

/// Whether something can go on.
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl<S: Screen> TestSession<S> {
    pub fn open(host: TestHost, opening: &Value) -> Self {
        Self {
            of: PhantomData,
            session: Session::open::<S>(host.clone().into(), opening),
            host,
            messages: 0,
        }
    }

    /// Lets everything that can go on do so.
    fn settle(&mut self) {
        let woken = Arc::new(Woken(AtomicBool::new(true)));
        let waker = Waker::from(Arc::clone(&woken));
        while woken.0.swap(false, Ordering::Relaxed) {
            self.session.work(&mut Context::from_waker(&waker));
        }
    }

    pub fn pass(&mut self, ms: u64) {
        let mut left = ms;
        self.settle();
        while let Some(passed) = self.session.next_due(left) {
            left = left.saturating_sub(passed);
            self.settle();
        }
        self.session.pass(left);
    }

    /// Sends messages as one batch and lets `ms` pass. The numbers come by themselves, `seen` only where the user saw an older update.
    pub fn say(&mut self, messages: impl IntoIterator<Item = Value>, ms: u64) {
        let seen = self.version();
        let messages = messages.into_iter().map(|mut message| {
            self.messages += 1;
            let is_of_user = !matches!(
                text(&message, "type"),
                "rows"
                    | "textView"
                    | "answer"
                    | "job"
                    | "files"
                    | "plan"
                    | "settings"
                    | "locale"
                    | "around"
                    | "repeat"
            );
            if let Some(says) = message.as_object_mut() {
                says.insert("n".to_owned(), self.messages.into());
                if is_of_user {
                    says.entry("seen").or_insert(seen.into());
                }
            }
            message
        });
        let messages: Vec<_> = messages.collect();
        self.session.receive(&messages);
        self.pass(ms);
    }

    fn version(&self) -> u64 {
        let memory = self.host.0.borrow();
        let version = memory.updates.last().and_then(|last| last.get("version"));
        version.and_then(Value::as_u64).unwrap_or_default()
    }

    /// What the screen saved last.
    pub fn state(&self) -> Option<Value> {
        let memory = self.host.0.borrow();
        let calls = memory
            .updates
            .iter()
            .filter_map(|update| update.get("calls"));
        let mut calls = calls.filter_map(Value::as_array).flatten();
        let last = calls.rfind(|call| call.get("name") == Some(&json!("saveState")));
        last.and_then(|call| call.get("state")).cloned()
    }

    pub fn failed(&self) -> Option<&Error> {
        self.session.failed()
    }

    pub fn close(&mut self) {
        self.session.close();
    }
}
