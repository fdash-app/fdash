//! How many matches there are, which number the current one has, and the way to the one with a number. The core counts
//! them in all of the file and in its parts, so only the matches of one part are asked for.

use fdash_contracts::TEXT_MATCHES_MAX;

use super::{MatchCount, Search, SearchState, Searched};
use crate::reader::{
    Counts, CountsPart, MatchesQuestion, ScanAnswer, ScanProgress, ScanQuestion, TextMatch,
};

#[derive(Debug, Clone, Copy)]
pub(super) struct Counting {
    pub scan: u64,
    /// The match whose number is asked for, and how many lie in the parts before; without it all are counted.
    numbered: Option<(TextMatch, u64)>,
}

/// The way to the match with a number.
#[derive(Debug, Clone, Copy)]
pub(super) struct Nth {
    /// The first is 1.
    number: u64,
    /// Its part is asked for its matches; without it all are counted first.
    asked: Option<NthAsked>,
}

#[derive(Debug, Clone, Copy)]
struct NthAsked {
    scan: u64,
    /// The end of the part.
    to: u64,
    /// Which of the matches that are asked for it is, from 1.
    left: u64,
}

impl Nth {
    pub(super) fn scan(&self) -> Option<u64> {
        self.asked.map(|asked| asked.scan)
    }
}

/// The first part of which `is_it` is true, told how many matches lie before it, and that number.
fn part_of(counts: &Counts, is_it: impl Fn(&CountsPart, u64) -> bool) -> Option<(CountsPart, u64)> {
    let mut before = 0;
    for part in &counts.parts {
        if is_it(part, before) {
            return Some((*part, before));
        }
        before += part.matches;
    }
    None
}

impl Search {
    /// A file that grew may have more matches than were counted.
    pub(super) fn forget_old_counts(&mut self, end: u64) {
        if self.counts.is_some() && end != self.counted_end {
            self.counts = None;
            self.number = None;
        }
    }

    /// Goes to the match with this number, the first is 1; to the last one when there are fewer. They are counted for it,
    /// also when that was stopped before.
    pub(crate) fn find_nth(&mut self, number: u64, searched: &mut Searched<'_>) {
        if self.query.text.is_empty() {
            return;
        }
        self.end_finding(searched.scans);
        self.forget_old_counts(searched.end);
        self.is_uncounted = false;
        if let Some(counting) = self
            .counting
            .take_if(|counting| counting.numbered.is_some())
        {
            searched.scans.cancel(counting.scan);
        }
        self.nth = Some(Nth {
            number,
            asked: None,
        });
        if self.counts.is_some() {
            self.ask_nth(searched);
        } else if self.counting.is_none() {
            self.ask_counts(searched);
        }
    }

    /// Asks for the matches of the part that holds the one wanted.
    fn ask_nth(&mut self, searched: &mut Searched<'_>) {
        let (Some(nth), Some(counts)) = (self.nth, &self.counts) else {
            return;
        };
        let number = nth.number.clamp(1, counts.matches.max(1));
        let Some((part, before)) = part_of(counts, |part, before| number <= before + part.matches)
        else {
            self.nothing_found(searched);
            return;
        };
        let to = part.byte + part.bytes;
        self.ask_nth_from(part.byte, to, number - before, number, searched);
    }

    fn ask_nth_from(
        &mut self,
        from: u64,
        to: u64,
        left: u64,
        number: u64,
        searched: &mut Searched<'_>,
    ) {
        let question = ScanQuestion::Matches(MatchesQuestion {
            query: self.query.clone(),
            from: Some(from),
            to: Some(to),
            back: false,
            limit: left.min(TEXT_MATCHES_MAX),
        });
        let scan = searched.scans.ask(question, searched.encoding);
        self.nth = Some(Nth {
            number,
            asked: Some(NthAsked { scan, to, left }),
        });
    }

    /// The matches of the part of the one wanted. That one to be brought into view, unless more lie before it than one
    /// answer holds.
    pub(super) fn nth_answered(
        &mut self,
        matches: &[TextMatch],
        searched: &mut Searched<'_>,
    ) -> Option<TextMatch> {
        let nth = self.nth.take()?;
        let asked = nth.asked?;
        let Some(last) = matches.last() else {
            self.nothing_found(searched);
            return None;
        };
        let came = matches.len() as u64;
        if came < asked.left && came >= TEXT_MATCHES_MAX {
            let from = last.byte + last.bytes.max(1);
            self.ask_nth_from(from, asked.to, asked.left - came, nth.number, searched);
            return None;
        }
        // No more than were asked for come, so it is the last of them.
        self.current = Some(*last);
        self.number = (came == asked.left).then_some(nth.number);
        self.tell_count();
        Some(*last)
    }

    /// Counts the matches of the whole file once, and which of them is the current one.
    pub(super) fn count(&mut self, searched: &mut Searched<'_>) {
        if self.counting.is_some() || self.number.is_some() || self.is_uncounted {
            return;
        }
        if self.counts.is_some() {
            self.ask_number(searched);
        } else {
            self.ask_counts(searched);
        }
    }

    fn ask_counts(&mut self, searched: &mut Searched<'_>) {
        self.counted_end = searched.end;
        self.ask_counting(ScanQuestion::Counts(self.query.clone()), None, searched);
    }

    fn ask_number(&mut self, searched: &mut Searched<'_>) {
        let (Some(current), Some(counts)) = (self.current, &self.counts) else {
            return;
        };
        let is_it = |part: &CountsPart, _| current.byte < part.byte + part.bytes;
        let Some((part, before)) = part_of(counts, is_it) else {
            return;
        };
        let question = ScanQuestion::Matches(MatchesQuestion {
            query: self.query.clone(),
            from: Some(part.byte),
            to: Some(current.byte + 1),
            back: false,
            limit: TEXT_MATCHES_MAX,
        });
        self.ask_counting(question, Some((current, before)), searched);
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

    pub(super) fn count_answered(&mut self, answer: ScanAnswer, searched: &mut Searched<'_>) {
        let Some(counting) = self.counting.take() else {
            return;
        };
        match (answer, counting.numbered) {
            (ScanAnswer::Counts(counts), None) => {
                self.counts = Some(counts);
                if self.nth.is_some() {
                    return self.ask_nth(searched);
                }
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
    }

    /// How far the counting of all is.
    pub(super) fn count_progressed(&mut self, progress: ScanProgress) {
        let is_all = |counting: &Counting| counting.numbered.is_none();
        if self.nth.is_some() {
            self.state = SearchState::Searching(progress);
        } else if self.finding.is_none()
            && self.current.is_some()
            && self.counting.as_ref().is_some_and(is_all)
        {
            self.state = SearchState::Found(MatchCount::Counting(progress));
        }
    }

    /// Says how many there are. Without a match gone to, what is said of the search holds.
    pub(super) fn tell_count(&mut self) {
        if self.current.is_none() {
            return;
        }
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
