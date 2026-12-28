//! What comes back to a text from the core: bytes, the token of the scans, what they found.

use super::TextViewer;
use crate::reader::{CoreFailure, News, RangeAnswer, ScanAnswer, ScanProgress};

impl TextViewer {
    pub fn ranged(&mut self, id: u64, answer: Result<RangeAnswer, String>) {
        let is_searched = self.is_searched();
        let news = self.text.ranged(id, answer);
        match news {
            News::Refreshed => self.refreshed(),
            News::Replaced => self.replaced(is_searched),
            News::NotRead(why) if self.follow.is_asking() => {
                self.follow.missed(why, self.now);
                self.at().pause(true);
            }
            News::Nothing | News::NotRead(_) => {}
        }
    }

    /// The text from memory is another one now.
    pub fn replace(&mut self) {
        let is_searched = self.is_searched();
        self.text.replace();
        self.replaced(is_searched);
    }

    fn refreshed(&mut self) {
        if self.follow.is_asking() {
            self.follow.answered();
            self.at().pause(false);
            // The reader may have scrolled up meanwhile.
            if self.view().is_at(self.follow.shown()) {
                self.at().show_end();
            }
        }
    }

    /// The file is another one. Who follows it sees its end. `is_searched`: something was looked for in the one before.
    fn replaced(&mut self, is_searched: bool) {
        self.element.searches_again |= is_searched && !self.follow.is_on();
        if self.follow.is_on() {
            self.follow.anew();
            self.at().reopen_at_end();
        }
    }

    /// The token of the scans with its life in seconds.
    pub fn token(&mut self, answer: Result<(String, u64), String>) {
        self.text.token(answer, self.now);
    }

    pub fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        self.text.progressed(scan, progress);
    }

    pub fn scanned(&mut self, scan: u64, answer: Result<ScanAnswer, CoreFailure>) {
        self.text.scanned(scan, answer);
    }
}
