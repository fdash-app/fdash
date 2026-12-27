//! Searching from the place that is seen, and bringing what was found into view.

use crate::loaded::Target;
use crate::scans::TextMatch;
use crate::search::Searched;
use crate::viewer::TextViewer;

/// Where in the view a match is shown that was not seen: with some of the text before it.
const FOUND_AT: f64 = 0.3;

impl TextViewer {
    pub(super) fn find(&mut self, back: bool) {
        self.find_bar.take(&mut self.search, &mut self.scans);
        let (top, bottom) = self.loaded.seen;
        let last = self.search.last();
        let last = last.filter(|found| (top..bottom).contains(&found.byte));
        let place = last.map_or(top, |last| last.byte);
        let mut searched = Searched {
            encoding: self.file.encoding,
            end: self.file.end(),
            scans: &mut self.scans,
        };
        self.search.find(back, place, &mut searched);
    }

    /// Brings a match into view.
    pub(super) fn show_found(&mut self, found: TextMatch) {
        let target = Target {
            byte: found.byte,
            until: found.byte + found.bytes,
            fraction: FOUND_AT,
        };
        let is_loaded = (self.loaded.from()..self.loaded.to()).contains(&found.byte);
        if is_loaded && !self.loader.is_going() {
            self.loader.stay();
            self.loaded.show(target, true);
        } else {
            self.loader.go_to(target);
        }
    }
}
