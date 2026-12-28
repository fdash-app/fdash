//! Going to places of a text, and what the drawing says of it.

use super::line_search::LineState;
use super::loaded::Target;
use super::positions::{position_of, target_of};
use super::{TextView, ViewFailure};
use crate::reader::TextReader;

impl TextView {
    /// The first byte that is seen, and the one behind the last. A drawing of what was loaded before may name others.
    pub fn see(&mut self, top: u64, bottom: u64) {
        if self.is_shown && !self.loader.is_going() {
            let (from, to) = (self.loaded.from(), self.loaded.to());
            let top = top.clamp(from, to);
            self.loaded.seen = (top, bottom.clamp(top, to));
        }
    }

    /// A finger began to scroll, or it and its momentum ended.
    pub fn touch(&mut self, is_touched: bool) {
        self.loaded.is_touched = is_touched;
    }

    /// The reader scrolls by a key.
    pub fn scroll(&mut self) {
        self.loader.stay();
        if !self.is_shown {
            // Who scrolls before the text is there wants its beginning.
            self.loader.go_to(Target::top(0));
        }
    }

    /// The thumb of the bar of the file is held at this part of its way, or let go.
    pub fn hold_bar(&mut self, position: Option<f64>, reader: &TextReader) {
        self.held = position.map(|position| position.clamp(0.0, 1.0));
        if let Some(position) = self.held {
            self.wanted = None;
            let (byte, fraction) = target_of(position, reader.start(), reader.end());
            self.loader.drag_to(Target {
                byte,
                until: byte,
                fraction,
            });
        }
    }

    /// Where the thumb of the bar is held.
    pub fn held(&self) -> Option<f64> {
        self.held
    }

    /// Exactly 0 at the beginning and 1 at the end.
    pub fn position(&self, reader: &TextReader) -> f64 {
        let (top, bottom) = self.loaded.seen;
        position_of(top, bottom, reader.start(), reader.end())
    }

    /// Goes to the beginning of a line.
    pub fn go_to(&mut self, byte: u64, reader: &mut TextReader) {
        let target = Target {
            until: byte + 1,
            ..Target::top(byte)
        };
        self.loader.stay();
        self.wanted = None;
        if self.is_loaded(byte) && byte <= reader.start() && !self.loader.is_going() {
            self.loaded.show(target, false);
        } else if byte >= reader.end() {
            self.want(target, reader);
        } else {
            self.loader.go_to(target);
        }
    }

    pub(super) fn is_loaded(&self, byte: u64) -> bool {
        (self.loaded.from()..self.loaded.to()).contains(&byte)
    }

    /// Goes to the end the file has now, not when it was looked at last.
    pub fn go_to_end(&mut self, reader: &mut TextReader) {
        self.want(Target::END, reader);
    }

    /// Goes to a place at or behind the known end once it is known how large the file is now.
    fn want(&mut self, target: Target, reader: &mut TextReader) {
        self.wanted = Some(target);
        reader.refresh();
    }

    /// Goes to the end as it is known; what is missing up to it is only added when it is little.
    pub fn show_end(&mut self, reader: &TextReader) {
        self.loader.go_to_end(&reader.file, &self.loaded);
    }

    /// Whether it is on its way to another place.
    pub fn is_going(&self) -> bool {
        self.loader.is_going() || self.is_ending()
    }

    /// Whether it is on its way to the end.
    pub fn is_ending(&self) -> bool {
        self.loader.is_ending()
    }

    /// Whether it stands at `end`, which was reached once.
    pub fn is_at(&self, end: u64) -> bool {
        self.loader.is_at(&self.loaded, end)
    }

    /// The end that was shown when it was gone to; said once.
    pub fn take_reached(&mut self) -> Option<u64> {
        self.loader.reached.take()
    }

    /// Goes to a line by its number; the first is 1. The core has to find it.
    pub fn go_to_line(&mut self, line: u64, reader: &mut TextReader) {
        let encoding = reader.encoding();
        self.line_search.find(line, encoding, &mut reader.scans);
    }

    pub fn line_state(&self) -> &LineState {
        self.line_search.state()
    }

    /// The way to a line ends; what was said of it stays.
    pub fn stop_line(&mut self, reader: &mut TextReader) {
        self.line_search.stop(&mut reader.scans);
    }

    pub fn forget_line(&mut self, reader: &mut TextReader) {
        self.line_search.end(&mut reader.scans);
    }

    /// Reads nothing until it is told to go on; what is shown stays, and bytes that do not come are no failure.
    pub fn pause(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
    }

    /// Shows the end of the file after it became another one.
    pub fn reopen_at_end(&mut self) {
        self.failure = None;
        self.loader.open(Target::END);
    }

    /// Reads on after a failure. Another file is shown at the same place.
    pub fn retry(&mut self) {
        self.is_paused = false;
        if self.failure.take() == Some(ViewFailure::Changed) {
            self.loader.open(Target::top(self.loaded.seen.0));
        }
    }
}
