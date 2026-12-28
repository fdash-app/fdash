//! What the screen asks of the user interface: it goes out with the next update and is answered by a message.
use std::task::Waker;

use serde_json::{Map, Value};

use super::size::{MOST_BYTES, size_of, too_much};
use crate::screen::error::{Error, Result};
use crate::screen::limits::CALLS_AT_ONCE;

#[derive(Default)]
pub(crate) struct Calls {
    last: u64,
    /// Those that nobody has sent yet.
    open: Vec<Value>,
    /// Those without an answer.
    waiting: Vec<(u64, Value)>,
    answers: Vec<(u64, Result<Value>)>,
    wakers: Vec<Waker>,
}

impl Calls {
    /// Answers the number of the call.
    pub fn ask(&mut self, name: &str, mut says: Map<String, Value>) -> Result<u64> {
        says.insert("name".to_owned(), name.into());
        let what = match name {
            "startTask" => "The input of the task",
            _ => "What was asked for",
        };
        if let Some(problem) = too_much(what, &says) {
            return Err(problem);
        }
        self.last += 1;
        says.insert("id".to_owned(), self.last.into());
        self.waiting.push((self.last, says.clone().into()));
        self.open.push(says.into());
        Ok(self.last)
    }

    /// `message`: the answer to a call.
    pub fn answered(&mut self, message: &Value) {
        let Some(call) = message.get("call").and_then(Value::as_u64) else {
            return;
        };
        if take_out(&mut self.waiting, call).is_none() {
            return;
        }
        let answer = match message.get("error") {
            None => Ok(message.get("result").cloned().unwrap_or_default()),
            Some(error) => {
                let text = |name: &str| error.get(name).and_then(Value::as_str);
                Err(Error::coded(
                    text("message").unwrap_or_default(),
                    text("code"),
                ))
            }
        };
        self.answers.push((call, answer));
        self.wake();
    }

    /// Something happened that work may wait for.
    pub fn wake(&mut self) {
        self.wakers.drain(..).for_each(Waker::wake);
    }

    pub fn wait(&mut self, waker: &Waker) {
        if !self.wakers.iter().any(|known| known.will_wake(waker)) {
            self.wakers.push(waker.clone());
        }
    }

    pub fn take_answer(&mut self, call: u64) -> Option<Result<Value>> {
        take_out(&mut self.answers, call)
    }

    /// Nobody waits for the answer any more.
    pub fn forget(&mut self, call: u64) {
        self.answers.retain(|(known, _)| *known != call);
    }

    /// The calls to send now: the new ones, or with `is_again` all that wait for an answer, as they may have been lost on the way. The
    /// user interface passes over one it knows.
    pub fn take(&mut self, is_again: bool) -> Vec<Value> {
        if is_again {
            self.open = self.waiting.iter().map(|(_, says)| says.clone()).collect();
        }
        let now = self.open.len().min(CALLS_AT_ONCE);
        self.open.drain(..now).collect()
    }

    pub fn has_open(&self) -> bool {
        !self.open.is_empty()
    }
}

/// What belongs to a call. Few are under way at a time, so a list is enough.
pub(super) fn take_out<T>(all: &mut Vec<(u64, T)>, call: u64) -> Option<T> {
    let place = all.iter().position(|(known, _)| *known == call)?;
    Some(all.remove(place).1)
}

/// The calls in as few updates as they fit into; the first one is sent with what `taken` bytes say.
pub(crate) fn parcels(taken: usize, calls: Vec<Value>) -> Vec<Vec<Value>> {
    let mut full = vec![];
    let mut last = vec![];
    let mut room = MOST_BYTES.saturating_sub(taken);
    for call in calls {
        let size = size_of(&call) + 1;
        if size > room {
            full.push(std::mem::take(&mut last));
            room = MOST_BYTES;
        }
        room = room.saturating_sub(size);
        last.push(call);
    }
    full.push(last);
    full
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn calls_that_do_not_fit_into_one_update_go_into_several() {
        let call = json!("x".repeat(200 * 1024));
        let sent = parcels(MOST_BYTES - 100, vec![call.clone(), call.clone(), call]);
        assert_eq!(sent.iter().map(Vec::len).collect::<Vec<_>>(), [0, 2, 1]);
    }

    #[test]
    fn one_that_is_too_large_is_refused() {
        let mut calls = Calls::default();
        let says = Map::from_iter([("input".to_owned(), json!("x".repeat(600 * 1024)))]);
        let problem = calls.ask("startTask", says).unwrap_err();
        assert_eq!(
            problem.message(),
            "The input of the task is 601 KiB, and a screen can take 512 KiB at once"
        );
    }

    #[test]
    fn at_most_a_hundred_go_out_at_once() {
        let mut calls = Calls::default();
        for _ in 0..130 {
            calls.ask("close", Map::new()).unwrap();
        }
        assert_eq!(calls.take(false).len(), 100);
        assert!(calls.has_open());
        assert_eq!(calls.take(false).len(), 30);
        assert_eq!(calls.take(true).len(), 100);
    }
}
