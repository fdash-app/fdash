//! What came back from the core, as far as it concerns one view.

use super::loaded::Target;
use super::search::Searched;
use super::{TextView, ViewFailure};
use crate::reader::{ScanAnswer, ScanProgress, Scanned, TextReader};

impl TextView {
    /// It is known how large the file is now.
    pub fn refreshed(&mut self, reader: &TextReader) {
        match self.wanted.take() {
            Some(Target::END) => self.show_end(reader),
            Some(target) => self.loader.go_to(target),
            None => {}
        }
    }

    /// The file is another one: nothing that is known of it holds. What is shown stays until [`Self::reopen_at_end`]
    /// or [`Self::changed`] says what comes of it.
    pub fn forget(&mut self, reader: &mut TextReader) {
        self.search.clear(&mut reader.scans);
        self.numbers.switch(self.numbers.is_on, &mut reader.scans);
        self.line_search.end(&mut reader.scans);
        self.selection.clear();
        self.copying.end();
        self.wanted = None;
        self.is_paused = false;
    }

    /// Shows the end of the other file.
    pub fn reopen_at_end(&mut self) {
        self.loader.open(Target::END);
    }

    /// The other file is opened when the text was only just being opened, else it is a failure.
    pub fn changed(&mut self) {
        if self.loader.is_opening() && self.tries > 1 {
            // It changed while it was read.
            self.tries -= 1;
        } else {
            self.failure = Some(ViewFailure::Changed);
        }
    }

    /// Bytes did not come: what waits for them is given up.
    pub fn give_up(&mut self) {
        self.wanted = None;
        self.copying.end();
    }

    /// Nothing more is read until [`Self::retry`].
    pub fn fail(&mut self, why: String) {
        self.failure = Some(ViewFailure::NotRead(why));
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

    /// What [`TextReader::scanned`] gave.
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

    pub fn scan_failed(&mut self, scan: u64, why: &str) {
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
