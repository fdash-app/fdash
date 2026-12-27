//! What is typed to be found, when it is searched, and what is said meanwhile.

use fdash_contracts::TEXT_QUERY_MAX_LENGTH;

use crate::said::{Said, SaidKey, count, failed, said, said_with, scanning};
use crate::scans::{Query, Scans};
use crate::search::{MatchCount, Search, SearchState};

/// How long after the last letter a small file is searched; a large one waits for Enter.
const TYPED_MS: u64 = 200;
/// How long a search may take until it is said that it goes on, with a way to stop it.
const LONG_MS: u64 = 300;

#[derive(Debug, Default)]
pub(crate) struct FindBar {
    pub text: String,
    pub match_case: bool,
    typed: Option<u64>,
    long: Option<u64>,
    is_long: bool,
    /// Something is typed that a large file is not searched for by itself.
    waits_for_enter: bool,
}

impl FindBar {
    pub(crate) fn edited(
        &mut self,
        text: &str,
        is_small: bool,
        now: u64,
        search: &mut Search,
        scans: &mut Scans,
    ) {
        let most = usize::try_from(TEXT_QUERY_MAX_LENGTH).unwrap_or(usize::MAX);
        self.text = text.chars().take(most).collect();
        self.take(search, scans);
        self.typed = is_small.then_some(now + TYPED_MS);
        self.waits_for_enter = !is_small && !self.text.is_empty();
    }

    /// What is typed is another query than the last one: what was found of that is forgotten.
    pub(crate) fn take(&mut self, search: &mut Search, scans: &mut Scans) {
        self.typed = None;
        self.waits_for_enter = false;
        let query = Query {
            text: self.text.clone(),
            match_case: self.match_case,
        };
        if *search.query() != query {
            search.reset(query, scans);
        }
    }

    /// Whether what was typed is to be searched now.
    pub(crate) fn is_due(&mut self, now: u64) -> bool {
        self.typed.take_if(|due| *due <= now).is_some()
    }

    pub(crate) fn end(&mut self) {
        self.typed = None;
    }

    /// To be called after everything that may start or end a search.
    pub(crate) fn look(&mut self, search: &Search, now: u64) {
        if !search.is_busy() {
            self.long = None;
            self.is_long = false;
        } else if !self.is_long {
            let due = *self.long.get_or_insert(now + LONG_MS);
            self.is_long = now >= due;
        }
    }

    pub(crate) fn due(&self) -> Option<u64> {
        let long = self.long.filter(|_| !self.is_long);
        self.typed.into_iter().chain(long).min()
    }

    /// Whether a search takes long enough for a way to stop it.
    pub(crate) fn is_long(&self) -> bool {
        self.is_long
    }

    pub(crate) fn outcome(&self, search: &Search) -> Option<Said> {
        if self.waits_for_enter {
            return Some(said(SaidKey::PressEnter));
        }
        match search.state() {
            SearchState::Unknown => self.is_long.then(|| said(SaidKey::Searching)),
            SearchState::Searching(progress) => Some(scanning(
                *progress,
                SaidKey::Searching,
                SaidKey::SearchingAt,
            )),
            SearchState::NotFound => Some(said(SaidKey::NotFound)),
            SearchState::Found(matches) => Some(counted(*matches)),
            SearchState::Stopped => Some(said(SaidKey::Stopped)),
            SearchState::Failed(why) => Some(failed(SaidKey::SearchFailed, why)),
        }
    }
}

fn counted(matches: MatchCount) -> Said {
    match matches {
        MatchCount::Unknown => said(SaidKey::Found),
        MatchCount::Counting(progress) => {
            scanning(progress, SaidKey::Counting, SaidKey::CountingAt)
        }
        MatchCount::NotCounted => said(SaidKey::FoundNotCounted),
        MatchCount::Known { all, number: None } => {
            said_with(SaidKey::FoundOf, [("all", count(all))])
        }
        MatchCount::Known {
            all,
            number: Some(number),
        } => said_with(
            SaidKey::NumberOf,
            [("number", count(number)), ("all", count(all))],
        ),
    }
}
