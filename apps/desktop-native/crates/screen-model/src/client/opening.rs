//! One opening of a screen: the session of the core with what belongs to it.

use std::collections::HashSet;

use fdash_contracts::{
    Contract as _, ErrorBody, Json, ScreenCall, ScreenMessage, ScreenMessageAnswer, ScreenUpdate,
};

use super::outbox::Outbox;
use crate::session::{Left, ScreenSession};

#[derive(Debug)]
pub struct Opening {
    pub id: String,
    pub session: ScreenSession,
    pub outbox: Outbox,
    /// The calls of the plugin that were taken: after something was lost it sends all again that it has no answer to.
    taken: HashSet<u64>,
    /// Those of them that fdash still works on.
    answering: HashSet<u64>,
}

impl Opening {
    pub fn new(id: String) -> Self {
        Self {
            id,
            session: ScreenSession::default(),
            outbox: Outbox::default(),
            taken: HashSet::new(),
            answering: HashSet::new(),
        }
    }

    pub const fn is_drawn(&self) -> bool {
        self.session.view().screen.version > 0
    }

    /// The plugin has answered everything, and fdash too.
    pub fn is_settled(&self) -> bool {
        self.session.is_settled() && self.outbox.is_empty() && self.answering.is_empty()
    }

    /// Takes an update as the core sent it; `left`: what the session before had, until this one is drawn. Answers the calls
    /// that are new, each once, or why the screen cannot be drawn.
    pub fn update(&mut self, update: Json, left: Option<Left>) -> Result<Vec<ScreenCall>, String> {
        let update = ScreenUpdate::parse(update).map_err(|issues| {
            let first = issues.first();
            first.map_or_else(String::new, |one| format!("{}: {}", one.path, one.message))
        })?;
        if let Some(left) = left {
            self.session.go_on_from(left);
        }
        let mut calls = self.session.update(update)?;
        calls.retain(|call| self.taken.insert(id_of(call)));
        self.answering.extend(calls.iter().map(id_of));
        Ok(calls)
    }

    /// What fdash did for a call of the plugin.
    pub fn answer(&mut self, call: u64, answer: Result<Json, ErrorBody>) {
        self.answering.remove(&call);
        let (result, error) = match answer {
            Ok(result) => (Some(result), None),
            Err(error) => (None, Some(error)),
        };
        self.session.say(|n| {
            ScreenMessage::Answer(ScreenMessageAnswer {
                n,
                call,
                result,
                error,
            })
        });
    }
}

pub const fn id_of(call: &ScreenCall) -> u64 {
    match call {
        ScreenCall::StartTask(one) => one.id,
        ScreenCall::CancelTask(one) => one.id,
        ScreenCall::FollowTask(one) => one.id,
        ScreenCall::SaveState(one) => one.id,
        ScreenCall::OpenSettings(one) => one.id,
        ScreenCall::ShowFile(one) => one.id,
        ScreenCall::ChooseFiles(one) => one.id,
        ScreenCall::Close(one) => one.id,
    }
}
