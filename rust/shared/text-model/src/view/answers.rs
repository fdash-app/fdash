//! What came back from the core, as far as it concerns one view.

use super::loaded::Target;
use super::search::Searched;
use super::{TextView, ViewFailure};
use crate::reader::{News, ScanAnswer, ScanProgress, Scanned, TextReader, WhyNotRead};

impl TextView {
    /// Takes what an answer told of the file. When it is another one now, nothing that was known of it holds: that is a
    /// failure until [`Self::retry`] or [`Self::reopen_at_end`], and what is shown stays till then.
    pub fn told(&mut self, news: &News, reader: &mut TextReader) {
        match news {
            News::Nothing => {}
            News::Refreshed => self.refreshed(reader),
            News::Replaced => self.replaced(reader),
            News::NotRead(why) => self.not_read(why),
        }
    }

    /// It is known how large the file is now.
    fn refreshed(&mut self, reader: &TextReader) {
        match self.wanted.take() {
            Some(Target::END) => self.show_end(reader),
            Some(target) => self.loader.go_to(target),
            None => {}
        }
    }

    fn replaced(&mut self, reader: &mut TextReader) {
        self.end_scans(reader);
        self.selection.clear();
        self.copying.end();
        self.wanted = None;
        self.is_paused = false;
        if self.loader.is_opening() && self.tries > 1 {
            // It changed while it was read.
            self.tries -= 1;
        } else {
            self.failure = Some(ViewFailure::Changed);
        }
    }

    /// What waits for the bytes is given up. While it is paused that is no failure, and that the file is another one
    /// stays the failure: what is shown is of the old one.
    fn not_read(&mut self, why: &WhyNotRead) {
        self.wanted = None;
        self.copying.end();
        if !self.is_paused && self.failure != Some(ViewFailure::Changed) {
            self.failure = Some(ViewFailure::NotRead(why.clone()));
        }
    }

    /// Nobody looks at it any more: what it asked the core is cancelled.
    pub fn close(mut self, reader: &mut TextReader) {
        self.end_scans(reader);
    }

    /// Ends all that it asked of the whole file.
    fn end_scans(&mut self, reader: &mut TextReader) {
        self.search.clear(&mut reader.scans);
        self.numbers.switch(self.numbers.is_on, &mut reader.scans);
        self.line_search.end(&mut reader.scans);
        self.marks.end(&mut reader.scans);
    }

    /// How far a scan is. A scan of another view is left alone, here and in what follows.
    pub fn progressed(&mut self, scan: u64, progress: ScanProgress, reader: &TextReader) {
        if !reader.scans.is_running(scan) {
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

    /// What [`TextReader::scanned`] gave, or why a scan of [`TextReader::no_token`] failed.
    pub fn scanned(&mut self, scan: u64, answer: Scanned, reader: &mut TextReader) {
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => return self.scan_failed(scan, &why),
        };
        if self.search.owns(scan) {
            let mut searched = Searched::of(reader);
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
                self.go_to(found.byte, reader);
                self.numbers.learn(found);
                self.line_search.answered(found);
            }
            _ => {}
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
