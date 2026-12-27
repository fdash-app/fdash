//! Searching a file: the core finds the matches, whatever the size of the file. Which match is the current one, which
//! number it has, and how the search goes.

use fdash_contracts::TEXT_MATCHES_MAX;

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

#[derive(Debug, Clone, Copy)]
struct Counting {
    scan: u64,
    /// The match whose number is asked for, and how many lie in the parts before; without it all are counted.
    numbered: Option<(TextMatch, u64)>,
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
        self.finding.is_some() || self.counting.is_some()
    }

    pub(crate) fn owns(&self, scan: u64) -> bool {
        self.finding.is_some_and(|finding| finding.scan == scan)
            || self.counting.is_some_and(|counting| counting.scan == scan)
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
        let was_finding = self.finding.is_some();
        self.end(scans);
        self.is_uncounted = !was_finding;
        self.state = if was_finding {
            SearchState::Stopped
        } else {
            SearchState::Found(MatchCount::NotCounted)
        };
    }

    fn end(&mut self, scans: &mut Scans) {
        let scan = self.finding.take().map(|finding| finding.scan);
        let counted = self.counting.take().map(|counting| counting.scan);
        for scan in scan.into_iter().chain(counted) {
            scans.cancel(scan);
        }
    }

    /// Goes to the next match, or the previous one; around the ends of the file. The first search of a query starts at
    /// `place`.
    pub(crate) fn find(&mut self, back: bool, place: u64, searched: &mut Searched<'_>) {
        if self.query.text.is_empty() {
            return;
        }
        if let Some(finding) = self.finding.take() {
            searched.scans.cancel(finding.scan);
        }
        // A file that grew may have more matches than were counted.
        if self.counts.is_some() && searched.end != self.counted_end {
            self.counts = None;
            self.number = None;
        }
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
                    self.current = None;
                    self.state = SearchState::NotFound;
                    None
                }
                None => {
                    self.ask_next(finding.back, finding.at, true, searched);
                    None
                }
            };
        }
        let counting = self.counting.take()?;
        match (answer, counting.numbered) {
            (ScanAnswer::Counts(counts), None) => {
                self.counts = Some(counts);
                self.ask_number(searched);
            }
            (ScanAnswer::Matches(matches), Some((numbered, before))) => {
                if self.current == Some(numbered) {
                    // Too many before it to be asked for: only the count is said.
                    let is_last = matches
                        .last()
                        .is_some_and(|last| last.byte == numbered.byte);
                    self.number = is_last.then_some(before + matches.len() as u64);
                } else {
                    // The reader went on meanwhile.
                    self.ask_number(searched);
                }
            }
            _ => {}
        }
        if !self.is_busy() {
            self.tell_count();
        }
        None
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

    /// Counts the matches of the whole file once, and which of them is the current one.
    fn count(&mut self, searched: &mut Searched<'_>) {
        if self.counting.is_some() || self.number.is_some() || self.is_uncounted {
            return;
        }
        if self.counts.is_some() {
            return self.ask_number(searched);
        }
        self.counted_end = searched.end;
        self.ask_counting(ScanQuestion::Counts(self.query.clone()), None, searched);
    }

    fn ask_number(&mut self, searched: &mut Searched<'_>) {
        let (Some(current), Some(counts)) = (self.current, &self.counts) else {
            return;
        };
        let mut before = 0;
        for part in &counts.parts {
            if current.byte < part.byte + part.bytes {
                let question = ScanQuestion::Matches(MatchesQuestion {
                    query: self.query.clone(),
                    from: Some(part.byte),
                    to: Some(current.byte + 1),
                    back: false,
                    limit: TEXT_MATCHES_MAX,
                });
                return self.ask_counting(question, Some((current, before)), searched);
            }
            before += part.matches;
        }
    }

    fn ask_counting(
        &mut self,
        question: ScanQuestion,
        numbered: Option<(TextMatch, u64)>,
        searched: &mut Searched<'_>,
    ) {
        let scan = searched.scans.ask(question, searched.encoding);
        self.counting = Some(Counting { scan, numbered });
    }

    pub(crate) fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        if self.finding.is_some_and(|finding| finding.scan == scan) {
            self.state = SearchState::Searching(progress);
        } else if self.finding.is_none()
            && self
                .counting
                .is_some_and(|counting| counting.scan == scan && counting.numbered.is_none())
        {
            self.state = SearchState::Found(MatchCount::Counting(progress));
        }
    }

    pub(crate) fn failed(&mut self, scan: u64, message: &str) {
        if self.finding.is_some_and(|finding| finding.scan == scan) {
            self.finding = None;
        } else {
            self.counting = None;
        }
        self.state = SearchState::Failed(message.to_owned());
    }

    fn tell_count(&mut self) {
        self.state = SearchState::Found(match &self.counts {
            Some(counts) => MatchCount::Known {
                all: counts.matches,
                number: self.number,
            },
            None if self.is_uncounted => MatchCount::NotCounted,
            None => MatchCount::Unknown,
        });
    }
}
