//! Searching a file: the core finds the matches, whatever the size of the file. Which match is the current one, which
//! number it has, and how the search goes.

mod counts;

use counts::{Counting, Nth};

use crate::reader::{
    Counts, MatchesQuestion, Query, ScanAnswer, ScanProgress, ScanQuestion, Scans, TextEncoding,
    TextMatch, TextReader,
};

/// How a search goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SearchState {
    /// Nothing is searched, or nothing is known of it yet.
    #[default]
    Unknown,
    Searching(ScanProgress),
    NotFound,
    /// One was found and gone to.
    Found(MatchCount),
    /// The reader stopped it before one was found.
    Stopped,
    Failed(String),
}

/// What is known of how many matches there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchCount {
    Unknown,
    Counting(ScanProgress),
    /// The reader stopped the counting.
    NotCounted,
    Known {
        all: u64,
        /// Which of them is the current one, from 1; not known when too many lie before it.
        number: Option<u64>,
    },
}

/// The search for the next match, which goes on around the end of the file.
#[derive(Debug, Clone, Copy)]
struct Finding {
    scan: u64,
    back: bool,
    at: u64,
    is_around: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Search {
    query: Query,
    current: Option<TextMatch>,
    /// The number of the current match among all, from 1.
    number: Option<u64>,
    counts: Option<Counts>,
    /// The size of the file that was counted.
    counted_end: u64,
    /// The reader stopped the counting; not counted again for this query.
    is_uncounted: bool,
    last: Option<TextMatch>,
    finding: Option<Finding>,
    nth: Option<Nth>,
    counting: Option<Counting>,
    state: SearchState,
}

/// How the file is asked.
#[derive(Debug)]
pub(crate) struct Searched<'a> {
    pub scans: &'a mut Scans,
    pub encoding: TextEncoding,
    /// The size of the file as far as it is known.
    pub end: u64,
}

impl<'a> Searched<'a> {
    pub(crate) fn of(reader: &'a mut TextReader) -> Self {
        Self {
            encoding: reader.encoding(),
            end: reader.end(),
            scans: &mut reader.scans,
        }
    }
}

impl Search {
    pub(crate) fn query(&self) -> &Query {
        &self.query
    }

    pub(crate) fn current(&self) -> Option<TextMatch> {
        self.current
    }

    /// The match of the query before this one.
    pub(crate) fn last(&self) -> Option<TextMatch> {
        self.last
    }

    pub(crate) fn state(&self) -> &SearchState {
        &self.state
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.finding.is_some() || self.nth.is_some() || self.counting.is_some()
    }

    pub(crate) fn owns(&self, scan: u64) -> bool {
        self.is_finding(scan) || self.counting.is_some_and(|counting| counting.scan == scan)
    }

    /// Whether the scan is one that finds the match to go to.
    fn is_finding(&self, scan: u64) -> bool {
        let nth = self.nth.and_then(|nth| nth.scan());
        self.finding.map(|finding| finding.scan) == Some(scan) || nth == Some(scan)
    }

    /// Nothing is searched any more: the search is closed, or the file is another one.
    pub(crate) fn clear(&mut self, scans: &mut Scans) {
        self.end(scans);
        *self = Self::default();
    }

    /// Another query: what was found of the last one is forgotten.
    pub(crate) fn reset(&mut self, query: Query, scans: &mut Scans) {
        self.end(scans);
        *self = Self {
            query,
            last: self.current.or(self.last),
            ..Self::default()
        };
    }

    /// Ends what is going on; what was found stays.
    pub(crate) fn stop(&mut self, scans: &mut Scans) {
        if !self.is_busy() {
            return;
        }
        let was_finding = self.finding.is_some() || self.nth.is_some();
        self.end(scans);
        self.is_uncounted = !was_finding;
        if was_finding {
            self.state = SearchState::Stopped;
        } else if self.current.is_some() {
            self.state = SearchState::Found(MatchCount::NotCounted);
        }
    }

    fn end(&mut self, scans: &mut Scans) {
        self.end_finding(scans);
        if let Some(counting) = self.counting.take() {
            scans.cancel(counting.scan);
        }
    }

    fn end_finding(&mut self, scans: &mut Scans) {
        let finding = self.finding.take().map(|finding| finding.scan);
        let nth = self.nth.take().and_then(|nth| nth.scan());
        for scan in finding.into_iter().chain(nth) {
            scans.cancel(scan);
        }
    }

    /// Goes to the next match, or the previous one; around the ends of the file. The first search of a query starts at
    /// `place`.
    pub(crate) fn find(&mut self, back: bool, place: u64, searched: &mut Searched<'_>) {
        if self.query.text.is_empty() {
            return;
        }
        self.end_finding(searched.scans);
        self.forget_old_counts(searched.end);
        let at = self.current.map_or(place, |current| {
            current.byte + if back { 0 } else { current.bytes.max(1) }
        });
        self.ask_next(back, at, false, searched);
    }

    fn ask_next(&mut self, back: bool, at: u64, is_around: bool, searched: &mut Searched<'_>) {
        let is_under = back == is_around;
        let question = MatchesQuestion {
            query: self.query.clone(),
            from: is_under.then_some(at),
            to: (!is_under).then_some(at),
            back,
            limit: 1,
        };
        let scan = searched
            .scans
            .ask(ScanQuestion::Matches(question), searched.encoding);
        self.finding = Some(Finding {
            scan,
            back,
            at,
            is_around,
        });
    }

    /// Takes an answer; the match to be brought into view when one was found.
    pub(crate) fn answered(
        &mut self,
        scan: u64,
        answer: ScanAnswer,
        searched: &mut Searched<'_>,
    ) -> Option<TextMatch> {
        if let Some(finding) = self.finding.filter(|finding| finding.scan == scan) {
            self.finding = None;
            let ScanAnswer::Matches(matches) = answer else {
                return None;
            };
            return match matches.first() {
                Some(found) => {
                    self.step(*found, finding.back);
                    self.tell_count();
                    self.count(searched);
                    Some(*found)
                }
                None if finding.is_around => {
                    self.nothing_found(searched);
                    None
                }
                None => {
                    self.ask_next(finding.back, finding.at, true, searched);
                    None
                }
            };
        }
        match answer {
            ScanAnswer::Matches(matches) if self.is_finding(scan) => {
                self.nth_answered(&matches, searched)
            }
            answer => {
                self.count_answered(answer, searched);
                None
            }
        }
    }

    /// There is none in the whole file, so none are counted either.
    fn nothing_found(&mut self, searched: &mut Searched<'_>) {
        self.end(searched.scans);
        self.current = None;
        self.state = SearchState::NotFound;
    }

    fn step(&mut self, found: TextMatch, back: bool) {
        let all = self.counts.as_ref().map_or(0, |counts| counts.matches);
        self.current = Some(found);
        self.number = self.number.map(|number| {
            if all == 0 {
                number
            } else if back {
                (number + all - 2) % all + 1
            } else {
                number % all + 1
            }
        });
    }

    pub(crate) fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        if self.is_finding(scan) {
            self.state = SearchState::Searching(progress);
        } else if self.owns(scan) {
            self.count_progressed(progress);
        }
    }

    pub(crate) fn failed(&mut self, scan: u64, message: &str) {
        if self.finding.is_some_and(|finding| finding.scan == scan) {
            self.finding = None;
        } else {
            // Nothing leads to the match with a number without the counts.
            self.nth = None;
            self.counting.take_if(|counting| counting.scan == scan);
        }
        self.state = SearchState::Failed(message.to_owned());
    }
}
