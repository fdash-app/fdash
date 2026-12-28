//! What came back from the core, as far as it concerns one view.

use super::loaded::Target;
use super::search::Searched;
use super::{OpenView, TextView, ViewFailure};
use crate::reader::{News, ScanAnswer, ScanProgress, Scanned, WhyNotRead};

impl TextView {
    /// What waits for the bytes is given up. While it is paused that is no failure, and that the file is another one
    /// stays the failure: what is shown is of the old one.
    pub(crate) fn not_read(&mut self, why: &WhyNotRead) {
        if self.wanted.take().is_some() {
            self.line_search.missed();
        }
        self.copying.end();
        if !self.is_paused && self.failure != Some(ViewFailure::Changed) {
            self.failure = Some(ViewFailure::NotRead(why.clone()));
        }
    }

    fn scan_failed(&mut self, scan: u64, why: &str) {
        if self.numbers.owns(scan) {
            self.numbers.failed();
        } else if self.line_search.owns(scan) {
            self.line_search.failed(why);
        } else if self.marks.owns(scan) {
            self.marks.answered(Vec::new());
        } else if self.search.owns(scan) {
            self.search.failed(scan, why);
        }
    }
}

impl OpenView<'_> {
    /// Takes what an answer told of the file. When it is another one now, nothing that was known of it holds: that is a
    /// failure until [`TextView::retry`] or [`TextView::reopen_at_end`], and what is shown stays till then.
    pub(crate) fn told(&mut self, news: &News) {
        match news {
            News::Nothing => {}
            News::Refreshed => self.refreshed(),
            News::Replaced => self.replaced(),
            News::NotRead(why) => self.view.not_read(why),
        }
    }

    /// It is known how large the file is now.
    fn refreshed(&mut self) {
        match self.view.wanted.take() {
            Some(Target::END) => self.show_end(),
            Some(target) => self.view.loader.go_to(target),
            None => {}
        }
    }

    /// Shows another text where the view stands.
    pub(crate) fn reopen(&mut self) {
        self.forget();
        self.view.failure = None;
        // One that is still opening goes on to the place it was opened at.
        if !self.view.loader.is_opening() {
            let top = self.view.loaded.seen.0;
            self.view.loader.open(Target::top(top));
        }
    }

    /// Lets go what is known of a text that is another one now.
    fn forget(&mut self) {
        self.end_scans();
        self.view.selection.clear();
        self.view.copying.end();
        self.view.wanted = None;
        self.view.is_paused = false;
    }

    fn replaced(&mut self) {
        self.forget();
        if self.view.loader.is_opening() && self.view.tries > 1 {
            // It changed while it was read.
            self.view.tries -= 1;
        } else {
            self.view.failure = Some(ViewFailure::Changed);
        }
    }

    /// Ends all that it asked of the whole file.
    pub(crate) fn end_scans(&mut self) {
        self.view.search.clear(&mut self.reader.scans);
        self.view
            .numbers
            .switch(self.view.numbers.is_on, &mut self.reader.scans);
        self.view.line_search.end(&mut self.reader.scans);
        self.view.marks.end(&mut self.reader.scans);
    }

    /// How far a scan is. A scan of another view is left alone, here and in what follows.
    pub(crate) fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        if !self.reader.scans.is_running(scan) {
            return;
        }
        if self.view.numbers.owns(scan) {
            self.view.numbers.progressed(progress);
        } else if self.view.line_search.owns(scan) {
            self.view.line_search.progressed(progress);
        } else {
            self.view.search.progressed(scan, progress);
        }
    }

    /// What [`TextReader::scanned`] gave, or why a scan of [`TextReader::no_token`] failed.
    pub(crate) fn scanned(&mut self, scan: u64, answer: Scanned) {
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => return self.view.scan_failed(scan, &why),
        };
        if self.view.search.owns(scan) {
            let mut searched = Searched::of(self.reader);
            if let Some(found) = self.view.search.answered(scan, answer, &mut searched) {
                self.view.show_found(found);
            }
            return;
        }
        match answer {
            ScanAnswer::Matches(matches) if self.view.marks.owns(scan) => {
                self.view.marks.answered(matches);
            }
            ScanAnswer::Line(found) if self.view.numbers.owns(scan) => {
                self.view.numbers.answered(found, &mut self.view.loaded);
            }
            ScanAnswer::Line(found) if self.view.line_search.owns(scan) => {
                self.move_to(found.byte);
                self.view.numbers.learn(found);
                self.view.line_search.answered(found);
            }
            _ => {}
        }
    }
}
