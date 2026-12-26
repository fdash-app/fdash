//! Searching from the place that is seen, and bringing what was found into view.

use super::loader::Target;
use super::scans::TextMatch;
use super::search::Searched;
use super::viewer::TextViewer;
use super::window::rows;
use super::wrap::columns_of;

/// Where in the view a match is shown that was not seen: with some of the text before it.
const FOUND_AT: f64 = 0.3;

impl TextViewer {
    pub(super) fn find(&mut self, back: bool) {
        self.find_bar.take(&mut self.search, &mut self.scans);
        let is_seen = |found: &TextMatch| {
            let below = self.window.below_top(found.byte);
            below.is_some_and(|below| below >= 0.0 && below < self.window.height)
        };
        let last = self.search.last().filter(is_seen);
        let place = last.map_or(self.window.top(), |last| last.byte);
        let mut searched = Searched {
            encoding: self.file.encoding,
            end: self.file.end(),
            scans: &mut self.scans,
        };
        self.search.find(back, place, &mut searched);
    }

    /// Brings a match into view.
    pub(super) fn show_found(&mut self, found: TextMatch) {
        let is_loaded = (self.window.from()..self.window.to()).contains(&found.byte);
        let below = self
            .window
            .below_top(found.byte)
            .filter(|_| is_loaded && !self.loader.is_going());
        let height = self.window.height;
        match below {
            None => self.loader.go_to(Target {
                byte: found.byte,
                fraction: FOUND_AT,
            }),
            // The last row may be cut by the edge.
            Some(below) if below < 0.0 || below > height * 0.9 => {
                self.loader.stay();
                self.window.show_at(found.byte, height * FOUND_AT);
            }
            Some(_) => {}
        }
        self.show_across(found);
    }

    /// Scrolls across when a loaded match is out of sight there.
    fn show_across(&mut self, found: TextMatch) {
        let Some((block, row)) = self.window.row_of(found.byte) else {
            return;
        };
        let Some(laid) = self.window.blocks.get(block) else {
            return;
        };
        let begins = laid.place(row);
        let columns = |to| rows(columns_of(laid.block.slice(begins, to), self.file.encoding));
        let (from, to) = (columns(found.byte), columns(found.byte + found.bytes));
        let width = rows(self.text_columns());
        if from < self.left || to > self.left + width {
            let left = from - (width * FOUND_AT).min((width - (to - from)).max(0.0));
            self.left = left.clamp(0.0, self.most_left().max(0.0));
        }
    }
}
