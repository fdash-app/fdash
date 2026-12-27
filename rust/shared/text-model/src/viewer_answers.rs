//! What comes back to a text from the core: bytes, the token of the scans, what they found.

use crate::bytes::{News, RangeAnswer};
use crate::content::CoreFailure;
use crate::line_search::LineState;
use crate::loaded::Target;
use crate::scans::{ScanAnswer, ScanProgress};
use crate::search::Searched;
use crate::viewer::{Failure, TextViewer};
use crate::viewer_acts::Panel;

impl TextViewer {
    pub fn ranged(&mut self, id: u64, answer: Result<RangeAnswer, String>) {
        match answer {
            Ok(answer) => match self.file.bytes.take(id, answer) {
                News::Nothing => {}
                News::Refreshed => self.refreshed(),
                News::Replaced => self.replaced(),
            },
            Err(message) => {
                self.file.bytes.failed(id);
                self.range_failed(message);
            }
        }
    }

    fn refreshed(&mut self) {
        match self.wanted.take() {
            Some(Target::END) => self.loader.go_to_end(&self.file, &self.loaded),
            Some(target) => self.loader.go_to(target),
            None => {}
        }
        if self.follow.is_asking() {
            self.follow.answered();
            self.is_stalled = false;
            // The reader may have scrolled up meanwhile.
            if self.loader.is_at(&self.loaded, self.follow.shown()) {
                self.loader.go_to_end(&self.file, &self.loaded);
            }
        }
    }

    fn range_failed(&mut self, message: String) {
        self.wanted = None;
        self.copying = None;
        if self.follow.is_asking() {
            self.is_stalled = !self.follow.missed();
        }
        if !self.is_stalled {
            self.failure = Some(Failure::NotRead(message));
        }
    }

    /// The token of the scans with its life in seconds.
    pub fn token(&mut self, answer: Result<(String, u64), String>) {
        match answer {
            Ok((token, seconds)) => self.scans.token(token, seconds, self.now),
            Err(message) => {
                for scan in self.scans.no_token() {
                    self.scan_failed(scan, &message);
                }
            }
        }
    }

    pub fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        if !self.scans.is_running(scan) {
            return;
        }
        if self.numbers.owns(scan) {
            self.numbers.progressed(progress);
        } else if self.line_search.owns(scan) {
            self.line_search.progressed(progress);
        } else {
            self.search.progressed(scan, progress);
        }
    }

    pub fn scanned(&mut self, scan: u64, answer: Result<ScanAnswer, CoreFailure>) {
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => {
                if self.scans.failed(scan, &why) {
                    self.scan_failed(scan, &why.message);
                }
                return;
            }
        };
        if !self.scans.answered(scan) {
            return;
        }
        if self.search.owns(scan) {
            let mut searched = Searched {
                encoding: self.file.encoding,
                end: self.file.end(),
                scans: &mut self.scans,
            };
            if let Some(found) = self.search.answered(scan, answer, &mut searched) {
                self.show_found(found);
            }
            return;
        }
        match answer {
            ScanAnswer::Matches(matches) if self.marks.owns(scan) => self.marks.answered(matches),
            ScanAnswer::Line(found) if self.numbers.owns(scan) => {
                self.numbers.answered(found, &mut self.loaded);
            }
            ScanAnswer::Line(found) if self.line_search.owns(scan) => {
                self.go(found.byte);
                self.numbers.learn(found);
                self.line_search.answered(found);
                let is_there = matches!(
                    self.line_search.state(),
                    LineState::Found {
                        is_wanted: true,
                        ..
                    }
                );
                if is_there && self.panel == Some(Panel::Line) {
                    self.close_panel();
                }
            }
            _ => {}
        }
    }

    fn scan_failed(&mut self, scan: u64, message: &str) {
        if self.numbers.owns(scan) {
            self.numbers.failed();
        } else if self.line_search.owns(scan) {
            self.line_search.failed(message);
        } else if self.marks.owns(scan) {
            self.marks.answered(Vec::new());
        } else if self.search.owns(scan) {
            self.search.failed(scan, message);
        }
    }
}
