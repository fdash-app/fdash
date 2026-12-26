//! What comes back to a text from the core: bytes, the token of the scans, what they found.

use crate::bytes::{News, RangeAnswer};
use crate::layout::Layout;
use crate::loader::Target;
use crate::scans::{ScanAnswer, ScanFailure, ScanProgress};
use crate::search::Searched;
use crate::viewer::{Failure, Panel, TextViewer};

impl<L: Layout> TextViewer<L> {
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
        if std::mem::take(&mut self.is_end_wanted) {
            self.loader.go_to_end(&self.file, &self.window);
        }
        if self.follow.is_asking() {
            self.follow.answered();
            self.is_stalled = false;
            // The reader may have scrolled up meanwhile.
            if self
                .loader
                .is_at(&self.file, &self.window, self.follow.shown())
            {
                self.loader.go_to_end(&self.file, &self.window);
            }
        }
    }

    fn range_failed(&mut self, message: String) {
        self.is_end_wanted = false;
        self.copying = None;
        if self.follow.is_asking() && !self.follow.missed() {
            self.is_stalled = true;
        } else if !self.is_stalled {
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
        } else if self.line_bar.owns(scan) {
            self.line_bar.progressed(progress);
        } else {
            self.search.progressed(scan, progress);
        }
    }

    pub fn scanned(&mut self, scan: u64, answer: Result<ScanAnswer, (ScanFailure, String)>) {
        let answer = match answer {
            Ok(answer) => answer,
            Err((why, message)) => {
                if self.scans.failed(scan, why) {
                    self.scan_failed(scan, &message);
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
                self.numbers.answered(found, &mut self.window);
            }
            ScanAnswer::Line(found) if self.line_bar.owns(scan) => {
                self.loader.go_to(Target::top(found.byte));
                self.left = 0.0;
                self.numbers.learn(found);
                if self.line_bar.answered(found) && self.panel == Some(Panel::Line) {
                    self.close_panel();
                }
            }
            _ => {}
        }
    }

    fn scan_failed(&mut self, scan: u64, message: &str) {
        if self.numbers.owns(scan) {
            self.numbers.failed();
        } else if self.line_bar.owns(scan) {
            self.line_bar.failed(message);
        } else if self.marks.owns(scan) {
            self.marks.answered(Vec::new());
        } else if self.search.owns(scan) {
            self.search.failed(scan, message);
        }
    }
}
