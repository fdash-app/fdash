//! Keeps a described screen open for its tab: opens it, hands on what happens, and opens it again when the plugin or the
//! core was restarted. It asks for what is to be done outside ([`ScreenAsk`]) and is told of the time.

use fdash_contracts::{ErrorBody, ErrorCode, Json};
use fdash_contracts::{
    WsServerMessageScreenChangedPayload, WsServerMessageScreenChangedPayloadEnded,
};

use super::asks::{NotOpened, Phase, ScreenAsk};
use super::attempts::Attempts;
use super::last_words::LastWords;
use super::opening::Opening;
use super::outbox::{NotSent, Sent};
use crate::session::{ScreenSession, ScreenView, opened_again};

const AGAIN_MS: u64 = 500;
/// A tab that was closed waits so long for the answer to what was done in it.
const CLOSING_MS: u64 = 10_000;
/// One that lasted so long counts as well opened: what ends it later is a new failure.
const LASTED_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Due {
    Open,
    Lasted,
    End,
}

#[derive(Debug)]
pub struct ScreenClient {
    /// The sessions are named after it.
    name: String,
    sessions: u64,
    phase: Phase,
    now: Option<Opening>,
    /// The session before this one, as long as what was typed in it has no other.
    left: Option<ScreenSession>,
    attempts: Attempts,
    due: Option<(u64, Due)>,
    /// Its tab was closed.
    last_words: Option<LastWords>,
    asks: Vec<ScreenAsk>,
}

impl ScreenClient {
    /// `name`: no other screen has it, in any run of the app.
    pub fn new(name: String) -> Self {
        let mut client = Self {
            name,
            sessions: 0,
            phase: Phase::Opening,
            now: None,
            left: None,
            attempts: Attempts::default(),
            due: None,
            last_words: None,
            asks: Vec::new(),
        };
        client.open();
        client
    }

    pub const fn phase(&self) -> &Phase {
        &self.phase
    }

    /// Whether this is the session in use.
    pub fn runs(&self, session: &str) -> bool {
        self.now.as_ref().is_some_and(|now| now.id == session)
    }

    /// What to draw: the last drawing while the plugin comes back.
    pub fn view(&self) -> Option<&ScreenView> {
        let now = self.now.as_ref().map(|now| &now.session);
        let session = now.filter(|_| self.phase == Phase::Open);
        session.or(self.left.as_ref()).map(ScreenSession::view)
    }

    /// What to act on; `None` while the plugin hears nothing.
    pub fn session(&mut self) -> Option<&mut ScreenSession> {
        let is_open = self.phase == Phase::Open;
        let now = self.now.as_mut().filter(|_| is_open)?;
        Some(&mut now.session)
    }

    /// Where fields take what is typed. While the plugin comes back that is the session before: what is typed meanwhile goes
    /// into the next one with the rest.
    pub fn typing(&mut self) -> Option<&mut ScreenSession> {
        match self.phase {
            Phase::Open => self.session(),
            Phase::Opening => self.left.as_mut(),
            Phase::Ended(_) => None,
        }
    }

    /// The session that runs in the core, drawn or not.
    pub fn running(&mut self) -> Option<(&str, &mut ScreenSession)> {
        let now = self.now.as_mut()?;
        Some((&now.id, &mut now.session))
    }

    /// Its tab was closed, and nothing of the user waits any more.
    pub const fn is_finished(&self) -> bool {
        self.last_words.is_some() && self.now.is_none()
    }

    pub fn next_wake(&self) -> Option<u64> {
        let sending = self.now.as_ref().and_then(|now| now.outbox.next_wake());
        self.due.map(|(at, _)| at).into_iter().chain(sending).min()
    }

    /// Everything that is to be done after something happened, or when [`Self::next_wake`] came.
    pub fn settle(&mut self, now: u64) -> Vec<ScreenAsk> {
        if let Some((_, due)) = self.due.filter(|(at, _)| *at <= now) {
            self.due = None;
            match due {
                Due::Open => self.open(),
                Due::Lasted => self.attempts.reset(),
                Due::End => self.finish(),
            }
        }
        if self.last_words.is_some() && self.now.as_ref().is_some_and(Opening::is_settled) {
            self.finish();
        }
        if let Some(opening) = &mut self.now {
            opening.outbox.add(opening.session.take_messages());
            if let Some(messages) = opening.outbox.next(now) {
                let session = opening.id.clone();
                self.asks.push(ScreenAsk::Send { session, messages });
            }
        }
        std::mem::take(&mut self.asks)
    }

    fn opening(&mut self, session: &str) -> Option<&mut Opening> {
        self.now.as_mut().filter(|now| now.id == *session)
    }

    pub fn opened(&mut self, session: &str, answer: Result<(), NotOpened>, now: u64) {
        let Some(opening) = self.opening(session) else {
            return;
        };
        match answer {
            Ok(()) => opening.outbox.open(now),
            Err(NotOpened::Unreached) => self.again(None, now),
            Err(NotOpened::Refused(error)) => self.ended(error),
        }
    }

    pub fn sent(&mut self, session: &str, answer: Result<(), NotSent>, now: u64) {
        let Some(opening) = self.opening(session) else {
            return;
        };
        match opening.outbox.answered(answer, now) {
            Sent::Fine => {}
            Sent::Lost => self.again(None, now),
            Sent::PassedOver(message) => opening.session.refused(&message),
        }
    }

    pub fn answered(&mut self, session: &str, call: u64, answer: Result<Json, ErrorBody>) {
        if let Some(opening) = self.opening(session) {
            opening.answer(call, answer);
        }
    }

    /// Something of what the core told was lost.
    pub fn resync(&mut self) {
        if let Some(now) = &mut self.now {
            now.session.repeat();
        }
    }

    /// The core told of a session, perhaps of another one.
    pub fn told(&mut self, news: WsServerMessageScreenChangedPayload, now: u64) {
        let left = self.left.as_ref().map(ScreenSession::left);
        let Some(opening) = self.opening(&news.session) else {
            return;
        };
        // The answer to the opening may come later than this, and the user types already.
        opening.outbox.open(now);
        if let Some(update) = news.update {
            match opening.update(update, left) {
                Err(problem) => {
                    let message = format!("The plugin describes its screen wrongly: {problem}");
                    return self.ended(plugin_error(&message));
                }
                Ok(calls) => {
                    let session = news.session;
                    let calls = calls.into_iter().map(|call| ScreenAsk::Call {
                        session: session.clone(),
                        call,
                    });
                    let is_drawn = opening.is_drawn();
                    self.asks.extend(calls);
                    if is_drawn {
                        self.drawn(now);
                    }
                }
            }
        }
        match news.ended {
            None => {}
            Some(WsServerMessageScreenChangedPayloadEnded { error: Some(error) }) => {
                self.failed(error, now);
            }
            // The core closed it without an error: nobody was heard of for long, as the computer slept.
            Some(_) => self.again(None, now),
        }
    }

    fn drawn(&mut self, now: u64) {
        self.left = None;
        if self.phase != Phase::Open {
            self.phase = Phase::Open;
            self.due = Some((now + LASTED_MS, Due::Lasted));
        }
    }

    /// The user wants to try again.
    pub fn retry(&mut self) {
        self.attempts.reset();
        self.open();
    }

    /// Ends the session once the plugin has answered what the user did in it, or will not. `is_gone`: the tab stays without
    /// it.
    pub fn close(&mut self, is_gone: bool, now: u64) {
        if self.last_words.is_some() {
            return;
        }
        let view = self.view().filter(|_| self.phase == Phase::Open);
        self.last_words = Some(LastWords::new(is_gone, view));
        if self.phase == Phase::Open {
            self.due = Some((now + CLOSING_MS, Due::End));
        } else {
            self.finish();
        }
    }

    /// Nobody sees the screen any more: what was not stored is told.
    fn finish(&mut self) {
        let last = self.now.as_ref().filter(|now| now.is_drawn());
        let notices = last.map(|now| now.session.view().notices.list().to_vec());
        self.leave();
        if let Some(words) = &self.last_words {
            let left = self.left.take().map(|left| left.unstored());
            let news = words.of(&notices.unwrap_or_default(), &left.unwrap_or_default());
            self.asks.extend(news.into_iter().map(ScreenAsk::Tell));
        }
    }

    fn open(&mut self) {
        self.leave();
        self.sessions += 1;
        let session = format!("{}{}", self.name, self.sessions);
        self.now = Some(Opening::new(session.clone()));
        self.phase = Phase::Opening;
        self.asks.push(ScreenAsk::Open { session });
    }

    /// Ends the running session here and in the core.
    fn leave(&mut self) {
        self.due = None;
        let Some(opening) = self.now.take() else {
            return;
        };
        let is_drawn = opening.is_drawn();
        self.asks.push(ScreenAsk::Close {
            session: opening.id,
        });
        // One that was never drawn has nothing of the user, and what was left before it still waits.
        if is_drawn {
            self.left = Some(opening.session);
        }
    }

    fn failed(&mut self, error: ErrorBody, now: u64) {
        let detail = |name| error.details.as_ref().and_then(|details| details.get(name));
        let is_open = self.phase == Phase::Open;
        // What the plugin did wrong may come again with the same press, so the user has to know of it.
        if is_open
            && detail("tooMany").is_some()
            && let Some(session) = self.session()
        {
            session.tell(opened_again(error.message.clone()));
        }
        let retry_after = detail("retryAfterMs").and_then(whole_ms);
        // The process of the plugin ended under a screen that worked, or rests after that.
        if is_open || retry_after.is_some() {
            self.again(Some((error, retry_after.unwrap_or(AGAIN_MS))), now);
        } else {
            self.ended(error);
        }
    }

    /// `why`: the error and how long to wait for the first time.
    fn again(&mut self, why: Option<(ErrorBody, u64)>, now: u64) {
        if self.last_words.is_some() {
            return self.finish();
        }
        let (error, first) = why.unzip();
        let wait = self.attempts.next(first.unwrap_or(AGAIN_MS));
        if let Some(error) = error.filter(|_| self.attempts.are_too_many()) {
            return self.ended(error);
        }
        self.leave();
        self.phase = Phase::Opening;
        self.due = Some((now + wait, Due::Open));
    }

    fn ended(&mut self, error: ErrorBody) {
        if self.last_words.is_some() {
            return self.finish();
        }
        self.leave();
        self.phase = Phase::Ended(error);
    }
}

fn plugin_error(message: &str) -> ErrorBody {
    ErrorBody {
        code: ErrorCode::PluginError,
        message: message.into(),
        details: None,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a time to wait, never below zero"
)]
fn whole_ms(json: &Json) -> Option<u64> {
    json.as_number().map(|ms| ms.max(0.0) as u64)
}
