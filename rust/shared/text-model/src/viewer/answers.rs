//! What comes back to a text from the core: bytes, the token of the scans, what they found.

use super::TextViewer;
use super::acts::Panel;
use crate::reader::{CoreFailure, News, RangeAnswer, ScanAnswer, ScanProgress};
use crate::view::LineState;

impl TextViewer {
    pub fn ranged(&mut self, id: u64, answer: Result<RangeAnswer, String>) {
        match answer {
            Ok(answer) => match self.reader.ranged(id, answer) {
                News::Nothing => {}
                News::Refreshed => self.refreshed(),
                News::Replaced => self.replaced(),
            },
            Err(message) => {
                self.reader.range_failed(id);
                self.range_failed(message);
            }
        }
    }

    fn refreshed(&mut self) {
        self.view.refreshed(&self.reader);
        if self.follow.is_asking() {
            self.follow.answered();
            self.view.pause(false);
            // The reader may have scrolled up meanwhile.
            if self.view.is_at(self.follow.shown()) {
                self.view.show_end(&self.reader);
            }
        }
    }

    /// The file is another one. Who follows it sees its end.
    fn replaced(&mut self) {
        self.line_bar.end();
        self.view.forget(&mut self.reader);
        if self.follow.is_on() {
            self.follow.anew();
            self.view.reopen_at_end();
        } else {
            self.view.changed();
        }
    }

    fn range_failed(&mut self, message: String) {
        self.view.give_up();
        if self.follow.is_asking() {
            self.view.pause(!self.follow.missed());
        }
        if !self.view.is_paused() {
            self.view.fail(message);
        }
    }

    /// The token of the scans with its life in seconds.
    pub fn token(&mut self, answer: Result<(String, u64), String>) {
        match answer {
            Ok((token, seconds)) => self.reader.token(token, seconds, self.now),
            Err(message) => {
                for scan in self.reader.no_token() {
                    self.view.scan_failed(scan, &message);
                }
            }
        }
    }

    pub fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        self.view.progressed(scan, progress, &self.reader);
    }

    pub fn scanned(&mut self, scan: u64, answer: Result<ScanAnswer, CoreFailure>) {
        let Some(answer) = self.reader.scanned(scan, answer) else {
            return;
        };
        let was_counting = matches!(self.view.line_state(), LineState::Counting(_));
        self.view.scanned(scan, answer, &mut self.reader);
        let is_there = matches!(
            self.view.line_state(),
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
