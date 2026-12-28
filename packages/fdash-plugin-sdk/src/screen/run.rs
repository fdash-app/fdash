//! Runs an opened screen until the user closes it.
//!
//! A component has no clock, so waiting for messages is the only way to let time pass: `screen.next` answers nothing when none came in the
//! time it was given.
use std::future::poll_fn;
use std::rc::Rc;
use std::task::Poll;

use serde_json::Value;

use super::definition::Screen;
use super::error::Error;
use super::host::Fdash;
use super::session::{GATHER_MS, Session};
use crate::screens::ScreenRequest;
use crate::types::{CallInfo, ErrorCode, PluginError};
use crate::{failure, ui};

/// Work may set a timer while the wait for messages is under way, and that wait is never broken off, as messages would be lost. So it
/// ends by itself now and then as long as there is work.
const WORK_MS: u64 = 1000;
/// What a wait counts for that a message ended: nobody says how long it was. The user does something else first, so timers may be late.
const MESSAGE_MS: u64 = 10;

/// Runs a screen of the type `S` for a call of [`Screens::run`](crate::screens::Screens::run), until the user closes it.
pub async fn run<S: Screen>(call: CallInfo, request: ScreenRequest) -> Result<(), PluginError> {
    let opening = serde_json::from_str(&request.opening);
    let opening: Value = opening.map_err(|error| refused(&Error::from(error)))?;
    let session = Session::<S>::open(Rc::new(Fdash(call.id)), &opening);
    drive(session, |wait| ui::next(call.id, wait)).await
}

fn refused(error: &Error) -> PluginError {
    failure(ErrorCode::PluginError, error.message())
}

/// `next`: waits for messages, so many milliseconds at most.
async fn drive<S: Screen, Next>(
    mut session: Session<S>,
    next: impl Fn(Option<u32>) -> Next,
) -> Result<(), PluginError>
where
    Next: Future<Output = Result<Vec<String>, PluginError>>,
{
    loop {
        // What it begins to wait for says how long the wait for messages may be.
        poll_fn(|context| {
            session.work(context);
            Poll::Ready(())
        })
        .await;
        session.advance(0);
        let wait = wait_of(&session);
        let mut waiting =
            std::pin::pin!(next(wait.map(|ms| u32::try_from(ms).unwrap_or(u32::MAX))));
        let messages = poll_fn(|context| {
            loop {
                session.work(context);
                // Something of the author's own changed the screen meanwhile: nobody says when the time to gather is over.
                let soon = session.wait().filter(|ms| *ms <= GATHER_MS);
                let Some(soon) = soon.filter(|soon| wait.is_none_or(|wait| *soon < wait)) else {
                    break;
                };
                session.advance(soon);
            }
            match session.failed() {
                Some(error) => Poll::Ready(Err(refused(error))),
                None => waiting.as_mut().poll(context),
            }
        });
        let messages = match messages.await {
            Ok(messages) => messages,
            Err(PluginError {
                code: ErrorCode::Cancelled,
                ..
            }) => {
                session.close();
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        if messages.is_empty() {
            session.advance(wait.unwrap_or_default());
            continue;
        }
        let messages = messages
            .iter()
            .filter_map(|message| serde_json::from_str(message).ok());
        let messages: Vec<Value> = messages.collect();
        session.receive(&messages);
        session.advance(wait.unwrap_or(MESSAGE_MS).min(MESSAGE_MS));
    }
}

fn wait_of<S: Screen>(session: &Session<S>) -> Option<u64> {
    let most = match (session.waits_for_host(), session.has_work()) {
        (true, _) => Some(GATHER_MS),
        (false, true) => Some(WORK_MS),
        (false, false) => None,
    };
    session.wait().into_iter().chain(most).min()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::pin::pin;
    use std::task::{Context, Waker};

    use serde_json::json;

    use super::*;
    use crate::screen::testing::host::TestHost;
    use crate::screen::{Area, Cx, Result, State};

    struct Counter {
        name: State<String>,
        rang: u32,
    }

    impl Screen for Counter {
        async fn open(cx: Cx<Self>) -> Result<Self> {
            let name = cx.kv().get("name").await?.unwrap_or_default();
            Ok(Self { name, rang: 0 })
        }

        fn view(&self, ui: &mut Area<Self>) {
            ui.text(format!("{} {}", self.name.get(), self.rang));
            ui.button("Later").on_press(|_| {
                Self::work(async |cx| {
                    cx.after(500, |this| this.rang += 1);
                    Ok(())
                })
            });
        }

        fn saved_state(&self) -> impl serde::Serialize {
            self.rang
        }
    }

    type Said = Result<Vec<String>, PluginError>;

    /// Runs the screen with the answers of `next`, and tells how long each was to wait.
    fn drive_with(host: &TestHost, answers: Vec<Said>) -> (Vec<Option<u32>>, Said) {
        let answers = RefCell::new(VecDeque::from(answers));
        let waits = RefCell::new(vec![]);
        let session = Session::<Counter>::open(Rc::new(host.clone()), &json!({ "locale": "en" }));
        let mut run = pin!(drive(session, |wait| {
            waits.borrow_mut().push(wait);
            let answer = answers.borrow_mut().pop_front().unwrap();
            // A turn later, so that work goes on first.
            let mut is_later = false;
            poll_fn(move |_| match std::mem::replace(&mut is_later, true) {
                true => Poll::Ready(answer.clone()),
                false => Poll::Pending,
            })
        }));
        for _ in 0..100 {
            if let Poll::Ready(ended) = run.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                return (waits.take(), ended.map(|()| vec![]));
            }
        }
        panic!("it never ends");
    }

    fn closed() -> Said {
        Err(failure(ErrorCode::Cancelled, "closed"))
    }

    fn texts(host: &TestHost) -> Vec<String> {
        let memory = host.0.borrow();
        let elements = memory
            .updates
            .iter()
            .filter_map(|update| update["elements"].as_array());
        let texts = elements
            .flatten()
            .filter_map(|element| element["text"].as_str());
        texts.map(str::to_owned).collect()
    }

    #[test]
    fn lets_time_pass_by_waiting_for_messages() {
        let host = TestHost::default();
        host.0
            .borrow_mut()
            .kv
            .insert("name".to_owned(), json!("Ada"));
        let press = json!({ "type": "press", "id": "l0", "n": 1, "seen": 1 });
        let (waits, ended) = drive_with(&host, vec![Ok(vec![]), Ok(vec![]), closed()]);
        assert_eq!(ended.unwrap(), Vec::<String>::new());
        // Opening waits for the store; then the state is saved after a while; then only a message can change anything.
        assert_eq!(waits[0], Some(30));
        assert_eq!(texts(&host), ["Ada 0"]);
        let id = {
            let memory = host.0.borrow();
            let elements = memory.updates[0]["elements"].as_array().unwrap().clone();
            let button = elements.iter().find(|one| one["type"] == "button").unwrap();
            button["id"].clone()
        };
        let mut press = press;
        press["id"] = id;
        let host = TestHost::default();
        let mut answers = vec![Ok(vec![]), Ok(vec![]), Ok(vec![press.to_string()])];
        answers.extend(vec![Ok(vec![]); 8]);
        answers.push(closed());
        let (waits, _) = drive_with(&host, answers);
        assert_eq!(texts(&host), [" 0", " 1"]);
        assert_eq!(
            waits.last(),
            Some(&None),
            "it waits for messages alone: {waits:?}"
        );
    }

    #[test]
    fn a_screen_that_cannot_open_fails_with_the_reason() {
        let host = TestHost::default();
        host.0.borrow_mut().kv.insert("name".to_owned(), json!(7));
        let (_, ended) = drive_with(&host, vec![Ok(vec![]); 3]);
        let message = ended.unwrap_err().message;
        assert!(message.contains("expected a string"), "{message}");
    }
}
