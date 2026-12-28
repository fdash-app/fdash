//! What only the core can say of how a file is read (ADR-0060): which encoding of one byte its bytes are in, and the
//! letters of one that was chosen. It is asked for once.

use super::charset::{Charset, TextEncoding};
use super::ranges::Missing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingQuestion {
    /// Which one a file is in that is not UTF-8, as the bytes around this one show.
    Found(u64),
    Letters(TextEncoding),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodingAsk {
    pub id: u64,
    pub question: EncodingQuestion,
}

#[derive(Debug, Default)]
pub(super) struct Letters {
    wanted: Option<EncodingQuestion>,
    asked: Option<EncodingAsk>,
    /// What was found out about this file.
    found: Option<Charset>,
    chosen: Option<Charset>,
    last_id: u64,
}

impl Letters {
    /// How a file is read that is not UTF-8.
    pub(super) fn found(&mut self, byte: u64) -> Result<Charset, Missing> {
        let found = self.found.clone();
        found.ok_or_else(|| self.want(EncodingQuestion::Found(byte)))
    }

    pub(super) fn of(&mut self, encoding: TextEncoding) -> Result<Charset, Missing> {
        let known = self.chosen.clone();
        let known = known.filter(|charset| charset.encoding() == encoding);
        let known = known.or_else(|| Charset::of(encoding));
        known.ok_or_else(|| self.want(EncodingQuestion::Letters(encoding)))
    }

    const fn want(&mut self, question: EncodingQuestion) -> Missing {
        self.wanted = Some(question);
        Missing
    }

    /// The file is another one now.
    pub(super) fn forget(&mut self) {
        self.found = None;
        self.asked = None;
    }

    /// What was wanted since the last call and is not on its way. One that nobody wants any more may still come.
    pub(super) fn ask(&mut self) -> Option<EncodingAsk> {
        let question = self.wanted.take()?;
        let is_same = |asked: &EncodingAsk| match (asked.question, question) {
            (EncodingQuestion::Found(_), EncodingQuestion::Found(_)) => true,
            (asked, question) => asked == question,
        };
        if self.asked.as_ref().is_some_and(is_same) {
            return None;
        }
        self.last_id += 1;
        let id = self.last_id;
        self.asked = Some(EncodingAsk { id, question });
        self.asked
    }

    /// Takes the answer, or that there is none; `false` when nobody waits for it.
    pub(super) fn take(&mut self, id: u64, charset: Option<Charset>) -> bool {
        let Some(asked) = self.asked.take_if(|asked| asked.id == id) else {
            return false;
        };
        if charset.is_some() {
            match asked.question {
                EncodingQuestion::Found(_) => self.found = charset,
                EncodingQuestion::Letters(_) => self.chosen = charset,
            }
        }
        true
    }
}
