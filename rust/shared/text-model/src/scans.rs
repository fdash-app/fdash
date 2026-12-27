//! The questions to the core about a whole file: the numbers of lines and what is found (ADR-0051). They need a token of the
//! file, which is asked for first and renewed; a question that fails for a passing reason is asked once more.

use std::collections::BTreeMap;

use crate::content::CoreFailure;
use crate::encoding::TextEncoding;
use crate::said::{Said, SaidKey, count, said, said_with};

/// A token is not used in the last part of its life.
const TOKEN_MARGIN_MS: u64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub text: String,
    pub match_case: bool,
}

/// Where a text is found, of the places that begin at `from` or later and before `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchesQuestion {
    pub query: Query,
    pub from: Option<u64>,
    pub to: Option<u64>,
    /// The last ones instead of the first, the very last first.
    pub back: bool,
    pub limit: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanQuestion {
    /// The line that holds a byte.
    LineAt(u64),
    /// Where the line of a number begins; the last line for a number past the end.
    StartOfLine(u64),
    Matches(MatchesQuestion),
    /// How many matches there are in all of the file, and in its parts.
    Counts(Query),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextMatch {
    pub byte: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoundLine {
    /// The first line is 1.
    pub line: u64,
    /// Where it begins.
    pub byte: u64,
    /// How many the file has, once all of it was counted.
    pub lines: Option<u64>,
}

/// How many matches begin in a part of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountsPart {
    pub byte: u64,
    pub bytes: u64,
    pub matches: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Counts {
    pub matches: u64,
    pub parts: Vec<CountsPart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanAnswer {
    Line(FoundLine),
    Matches(Vec<TextMatch>),
    Counts(Counts),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanProgress {
    /// Other scans run first.
    Waiting,
    Read {
        read: u64,
        of: u64,
    },
}

impl ScanProgress {
    /// What a scan does, or with `at` how far it is.
    pub fn said(self, doing: SaidKey, at: SaidKey) -> Said {
        match self {
            Self::Read { read, of } if of > 0 => {
                let percent = u128::from(read) * 100 / u128::from(of);
                let percent = u64::try_from(percent).unwrap_or(100);
                said_with(at, [("percent", count(percent))])
            }
            _ => said(doing),
        }
    }
}

/// A question as it goes out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanAsk {
    pub token: String,
    pub encoding: TextEncoding,
    pub question: ScanQuestion,
}

/// What the app shall do for the scans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScanWish {
    Token,
    Ask(u64, ScanAsk),
    Cancel(u64),
}

#[derive(Debug, Clone)]
struct Running {
    encoding: TextEncoding,
    question: ScanQuestion,
    is_sent: bool,
    is_second: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Scans {
    last_id: u64,
    running: BTreeMap<u64, Running>,
    cancelled: Vec<u64>,
    /// With the time from which it is not used.
    token: Option<(String, u64)>,
    is_token_asked: bool,
}

impl Scans {
    pub(crate) fn ask(&mut self, question: ScanQuestion, encoding: TextEncoding) -> u64 {
        self.last_id += 1;
        let running = Running {
            encoding,
            question,
            is_sent: false,
            is_second: false,
        };
        self.running.insert(self.last_id, running);
        self.last_id
    }

    /// Nobody waits for the answer any more.
    pub(crate) fn cancel(&mut self, id: u64) {
        if self.running.remove(&id).is_some_and(|asked| asked.is_sent) {
            self.cancelled.push(id);
        }
    }

    /// What was wished since the last call.
    pub(crate) fn wishes(&mut self, now: u64) -> Vec<ScanWish> {
        let cancelled = std::mem::take(&mut self.cancelled).into_iter();
        let mut wishes: Vec<_> = cancelled.map(ScanWish::Cancel).collect();
        let mut unsent = self
            .running
            .iter_mut()
            .filter(|(_, asked)| !asked.is_sent)
            .peekable();
        if unsent.peek().is_none() {
            return wishes;
        }
        let Some((token, _)) = self.token.as_ref().filter(|(_, until)| now < *until) else {
            if !std::mem::replace(&mut self.is_token_asked, true) {
                wishes.push(ScanWish::Token);
            }
            return wishes;
        };
        for (id, asked) in unsent {
            asked.is_sent = true;
            let ask = ScanAsk {
                token: token.clone(),
                encoding: asked.encoding,
                question: asked.question.clone(),
            };
            wishes.push(ScanWish::Ask(*id, ask));
        }
        wishes
    }

    pub(crate) fn token(&mut self, token: String, seconds: u64, now: u64) {
        let life = seconds * 1000;
        self.is_token_asked = false;
        self.token = Some((
            token,
            now + life.saturating_sub(TOKEN_MARGIN_MS).max(life / 2),
        ));
    }

    /// There is no token: everything that waited for it has failed.
    pub(crate) fn no_token(&mut self) -> Vec<u64> {
        self.is_token_asked = false;
        let unsent = self.running.iter().filter(|(_, asked)| !asked.is_sent);
        let failed: Vec<_> = unsent.map(|(id, _)| *id).collect();
        self.running.retain(|_, asked| asked.is_sent);
        failed
    }

    /// Whether an answer is still waited for; it is not any more then.
    pub(crate) fn answered(&mut self, id: u64) -> bool {
        self.running.remove(&id).is_some()
    }

    /// Whether the failure of a question counts; else it is asked again, or nobody waits for it.
    pub(crate) fn failed(&mut self, id: u64, why: &CoreFailure) -> bool {
        let why = Passing::of(why);
        let Some(asked) = self.running.get_mut(&id) else {
            return false;
        };
        if why.is_none() || asked.is_second {
            self.running.remove(&id);
            return true;
        }
        (asked.is_second, asked.is_sent) = (true, false);
        if why == Some(Passing::Token) {
            self.token = None;
        }
        false
    }

    pub(crate) fn is_running(&self, id: u64) -> bool {
        self.running.contains_key(&id)
    }
}

/// A failure after which it is worth to ask again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Passing {
    /// The token does not hold any more.
    Token,
    /// The file was changed while it was read, which one that is written to often is.
    Changed,
}

impl Passing {
    fn of(why: &CoreFailure) -> Option<Self> {
        match (why.code.as_str(), why.reason.as_str()) {
            (_, "sourceChanged") => Some(Self::Changed),
            ("PERMISSION_DENIED", _) => Some(Self::Token),
            _ => None,
        }
    }
}
