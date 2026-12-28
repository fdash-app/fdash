//! Searching from the place that is seen, and bringing what was found into view.

use super::TextView;
use super::loaded::Target;
use super::search::{SearchState, Searched};
use crate::reader::{Query, TextMatch, TextReader};

/// Where in the view a match is shown that was not seen: with some of the text before it.
const FOUND_AT: f64 = 0.3;

impl TextView {
    /// What is looked for. Another query forgets what was found of the last one; it is not searched before a match is
    /// asked for. One longer than the core takes is cut.
    pub fn look_for(&mut self, mut query: Query, reader: &mut TextReader) {
        query.text = Query::cut(&query.text);
        if *self.search.query() != query {
            self.search.reset(query, &mut reader.scans);
        }
    }

    pub fn query(&self) -> &Query {
        self.search.query()
    }

    /// Goes to the next match, or the previous one; the first time from what is seen, and around the ends of the text.
    pub fn find(&mut self, back: bool, reader: &mut TextReader) {
        let (top, bottom) = self.loaded.seen;
        let last = self.search.last();
        let last = last.filter(|found| (top..bottom).contains(&found.byte));
        let place = last.map_or(top, |last| last.byte);
        self.search.find(back, place, &mut Searched::of(reader));
    }

    /// Goes to the match with this number, the first is 1; to the last one when there are fewer.
    pub fn find_nth(&mut self, number: u64, reader: &mut TextReader) {
        self.search.find_nth(number, &mut Searched::of(reader));
    }

    /// The match gone to.
    pub fn found(&self) -> Option<TextMatch> {
        self.search.current()
    }

    pub fn search_state(&self) -> &SearchState {
        self.search.state()
    }

    /// Whether something is searched or counted now.
    pub fn is_searching(&self) -> bool {
        self.search.is_busy()
    }

    /// Ends what is searched or counted; what was found stays.
    pub fn stop_search(&mut self, reader: &mut TextReader) {
        self.search.stop(&mut reader.scans);
    }

    /// Nothing is looked for any more.
    pub fn end_search(&mut self, reader: &mut TextReader) {
        self.search.clear(&mut reader.scans);
    }

    /// Brings a match into view.
    pub(super) fn show_found(&mut self, found: TextMatch) {
        let target = Target {
            byte: found.byte,
            until: found.byte + found.bytes,
            fraction: FOUND_AT,
        };
        if self.is_loaded(found.byte) && !self.loader.is_going() {
            self.loader.stay();
            self.loaded.show(target, true);
        } else {
            self.loader.go_to(target);
        }
    }
}
