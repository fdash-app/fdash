//! What comes back to a text from the core: bytes, the token of the scans, what they found.

use super::TextViewer;
use super::acts::Panel;
use crate::reader::{CoreFailure, News, RangeAnswer, ScanAnswer, ScanProgress};
use crate::view::LineState;

impl TextViewer {
    pub fn ranged(&mut self, id: u64, answer: Result<RangeAnswer, String>) {
        let is_searched = self.is_searched();
        let news = self.text.ranged(id, answer);
        match news {
            News::Refreshed => self.refreshed(),
            News::Replaced => self.replaced(is_searched),
            News::NotRead(why) if self.follow.is_asking() => {
                let is_over = self.follow.missed();
                self.at().pause(!is_over);
                if is_over {
                    // While it was paused this was no failure of the view.
                    self.at().not_read(&why);
                }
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
        self.line_bar.end();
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
        let was_counting = matches!(self.view().line_state(), LineState::Counting(_));
        if !self.text.scanned(scan, answer) {
            return;
        }
        let is_there = matches!(
            self.view().line_state(),
            LineState::Found {
                is_wanted: true,
                ..
            }
        );
        // Another answer may come while the line of an earlier question is still known.
        if was_counting && is_there && self.panel == Some(Panel::Line) {
            self.close_panel();
        }
    }
}
