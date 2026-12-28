//! Going to places of a text, and what the drawing says of it.

use super::line_search::LineState;
use super::loaded::Target;
use super::positions::{position_of, target_of};
use super::{OpenView, TextView, ViewFailure};
use crate::reader::TextReader;

impl TextView {
    /// A finger began to scroll, or it and its momentum ended.
    pub fn touch(&mut self, is_touched: bool) {
        self.loaded.is_touched = is_touched;
    }

    /// Where the thumb of the bar is held.
    pub fn held(&self) -> Option<f64> {
        self.held
    }

    /// Exactly 0 at the beginning and 1 at the end.
    pub(crate) fn position(&self, reader: &TextReader) -> f64 {
        let (top, bottom) = self.loaded.seen;
        position_of(top, bottom, reader.start(), reader.end())
    }

    pub(super) fn is_loaded(&self, byte: u64) -> bool {
        (self.loaded.from()..self.loaded.to()).contains(&byte)
    }

    /// Whether it is on its way to another place.
    pub fn is_going(&self) -> bool {
        self.loader.is_going() || self.is_ending()
    }

    /// Whether it is not yet where it was gone to, though perhaps nothing moves: how large the file is may be asked first.
    pub fn is_on_the_way(&self) -> bool {
        self.loader.is_going() || self.wanted.is_some()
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

    pub fn line_state(&self) -> &LineState {
        self.line_search.state()
    }

    /// Reads nothing until it is told to go on; what is shown stays, and bytes that do not come are no failure.
    pub fn pause(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
        if is_paused && matches!(self.failure, Some(ViewFailure::NotRead(_))) {
            self.failure = None;
        }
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

impl OpenView<'_> {
    /// The first byte that is seen, and the one behind the last. A drawing of what was loaded before may name others.
    pub fn see(&mut self, top: u64, bottom: u64) {
        if !self.view.is_shown || self.view.loader.is_going() {
            return;
        }
        let (from, to) = (self.view.loaded.from(), self.view.loaded.to());
        let top = top.clamp(from, to);
        self.view.loaded.seen = (top, bottom.clamp(top, to));
        if self.view.line_search.is_left(top) {
            self.end_counting();
        }
    }

    /// The reader scrolls by a key.
    pub fn scroll(&mut self) {
        self.view.loader.stay();
        if self.view.is_shown {
            self.end_counting();
        } else {
            // Who scrolls before the text is there wants its beginning.
            self.leave_line();
            self.view.loader.go_to(Target::top(0));
        }
    }

    /// Who goes elsewhere is not pulled to the line that was wanted before.
    pub(crate) fn leave_line(&mut self) {
        let is_on_the_way = self.view.is_on_the_way();
        let scans = &mut self.reader.scans;
        self.view.line_search.leave(is_on_the_way, scans);
    }

    /// The lines are not counted any more; a line that was found is still gone to.
    pub(crate) fn end_counting(&mut self) {
        self.view.line_search.leave(false, &mut self.reader.scans);
    }

    /// The thumb of the bar of the file is held at this part of its way, or let go.
    pub fn hold_bar(&mut self, position: Option<f64>) {
        self.view.held = position.map(|position| position.clamp(0.0, 1.0));
        if let Some(position) = self.view.held {
            self.leave_line();
            self.view.wanted = None;
            let (byte, fraction) = target_of(position, self.reader.start(), self.reader.end());
            self.view.loader.drag_to(Target {
                byte,
                until: byte,
                fraction,
            });
        }
    }

    /// Goes to the beginning of a line.
    pub fn go_to(&mut self, byte: u64) {
        self.leave_line();
        self.move_to(byte);
    }

    pub(super) fn move_to(&mut self, byte: u64) {
        let target = Target {
            until: byte + 1,
            ..Target::top(byte)
        };
        self.view.loader.stay();
        self.view.wanted = None;
        if self.view.is_loaded(byte) && byte <= self.reader.start() && !self.view.loader.is_going()
        {
            self.view.loaded.show(target, false);
        } else if byte >= self.reader.end() {
            self.want(target);
        } else {
            self.view.loader.go_to(target);
        }
    }

    /// Loads the text around the place anew, as its lines are cut in another way now. What is selected and found stays.
    pub(crate) fn load_again(&mut self) {
        if !self.view.is_shown || self.view.loader.is_going() {
            // What is loaded next is cut so already.
            return;
        }
        let (top, bottom) = self.view.loaded.seen;
        let is_at_end = self.view.loader.is_ending()
            || (top > self.reader.start() && bottom >= self.reader.end());
        self.view.loader.go_to(if is_at_end {
            Target::END
        } else {
            Target::top(top)
        });
    }

    /// Goes to the end the file has now, not when it was looked at last.
    pub fn go_to_end(&mut self) {
        self.leave_line();
        self.want(Target::END);
    }

    /// Goes to a place at or behind the known end once it is known how large the file is now.
    fn want(&mut self, target: Target) {
        self.view.wanted = Some(target);
        self.reader.refresh();
    }

    /// Goes to the end as it is known; what is missing up to it is only added when it is little.
    pub fn show_end(&mut self) {
        self.view
            .loader
            .go_to_end(&self.reader.file, &self.view.loaded);
    }

    /// Goes to a line by its number; the first is 1. The core has to find it.
    pub fn go_to_line(&mut self, line: u64) {
        let stands = !self.view.is_on_the_way();
        let stands = stands.then_some(self.view.loaded.seen.0);
        let scans = &mut self.reader.scans;
        self.view.line_search.find(line, stands, scans);
    }
}
