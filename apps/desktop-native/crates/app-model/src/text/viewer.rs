//! A text in a tab: joins what is read of it, the search, the numbers and the following, and says what to ask next.

use super::bytes::RangeAsk;
use super::file::TextFile;
use super::find_bar::FindBar;
use super::follow::Follow;
use super::line_bar::LineBar;
use super::loader::{Loader, Target, Work};
use super::marks::FoundMarks;
use super::numbers::LineNumbers;
use super::scans::{ScanAsk, ScanWish, Scans, TextMatch};
use super::search::{Search, Searched};
use super::selection::{Selection, copied};
use super::viewer_acts::TextAxis;
use super::window::{TextWindow, rows};
use super::wrap::columns_of;

/// How long the text has to stand still until its place is kept with the tab.
const REST_MS: u64 = 500;
/// How often the text moves while the pointer is dragged past its edge.
const PULL_MS: u64 = 30;
const MOST_PULLED: f64 = 3.0;
/// Where in the view a match is shown that was not seen: with some of the text before it.
const FOUND_AT: f64 = 0.3;
const TRIES: u32 = 3;

/// The options of the viewer, which are settings of the plugin that shows texts in the web app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextOptions {
    pub word_wrap: bool,
    pub line_numbers: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            word_wrap: true,
            line_numbers: false,
        }
    }
}

impl TextOptions {
    pub const fn is_on(self, option: TextOption) -> bool {
        match option {
            TextOption::WordWrap => self.word_wrap,
            TextOption::LineNumbers => self.line_numbers,
        }
    }

    /// Switches one, and says what it is now.
    pub const fn toggle(&mut self, option: TextOption) -> bool {
        match option {
            TextOption::WordWrap => self.word_wrap = !self.word_wrap,
            TextOption::LineNumbers => self.line_numbers = !self.line_numbers,
        }
        self.is_on(option)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOption {
    WordWrap,
    LineNumbers,
}

/// What the app shall do for a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAsk {
    Range(RangeAsk),
    /// The token for the scans.
    Token,
    Scan(u64, ScanAsk),
    CancelScan(u64),
    Copy(String),
    Toggle(TextOption),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Find,
    Line,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The file is another one now.
    Changed,
    NotRead(String),
}

#[derive(Debug)]
pub struct TextViewer {
    pub(super) file: TextFile,
    pub(super) window: TextWindow,
    pub(super) loader: Loader,
    pub(super) follow: Follow,
    pub(super) numbers: LineNumbers,
    pub(super) search: Search,
    pub(super) marks: FoundMarks,
    pub(super) find_bar: FindBar,
    pub(super) line_bar: LineBar,
    pub(super) scans: Scans,
    pub(super) selection: Selection,
    pub(super) panel: Option<Panel>,
    /// The keys go to the field of the panel, not to the text.
    pub(super) is_field_used: bool,
    /// What fits, as the drawing told it: rows, and columns with those of the numbers.
    pub(super) height: f64,
    pub(super) width: usize,
    pub(super) options: TextOptions,
    /// How many columns are scrolled out of sight.
    pub(super) left: f64,
    /// Where the thumb of a bar is held.
    pub(super) held: Option<(TextAxis, f64)>,
    pub(super) failure: Option<Failure>,
    /// Nothing is read until the file that is followed can be read again.
    pub(super) is_stalled: bool,
    /// Something is said until something else is.
    pub(super) news: Option<String>,
    pub(super) is_shown: bool,
    pub(super) tries: u32,
    /// The end the file has now is wanted, which is asked for first.
    pub(super) is_end_wanted: bool,
    pub(super) copying: Option<(u64, u64)>,
    pub(super) asks: Vec<TextAsk>,
    pub(super) now: u64,
    has_more: bool,
    pull_due: Option<u64>,
    /// The place last seen, when it is kept, and the kept one.
    seen: u64,
    rest_due: Option<u64>,
    kept: u64,
}

impl TextViewer {
    /// Shows the text from the byte `place` on.
    pub fn new(place: u64, options: TextOptions, now: u64) -> Self {
        let mut viewer = Self {
            file: TextFile::default(),
            window: TextWindow::default(),
            loader: Loader::default(),
            follow: Follow::default(),
            numbers: LineNumbers::default(),
            search: Search::default(),
            marks: FoundMarks::default(),
            find_bar: FindBar::default(),
            line_bar: LineBar::default(),
            scans: Scans::default(),
            selection: Selection::default(),
            panel: None,
            is_field_used: false,
            height: 25.0,
            width: 80,
            options,
            left: 0.0,
            held: None,
            failure: None,
            is_stalled: false,
            news: None,
            is_shown: false,
            tries: TRIES,
            is_end_wanted: false,
            copying: None,
            asks: Vec::new(),
            now,
            has_more: false,
            pull_due: None,
            seen: place,
            rest_due: None,
            kept: place,
        };
        viewer.numbers.is_on = options.line_numbers;
        viewer.loader.open(Target::top(place));
        viewer
    }

    pub fn set_options(&mut self, options: TextOptions) {
        if self.options.line_numbers != options.line_numbers {
            self.numbers.switch(options.line_numbers, &mut self.scans);
        }
        if self.options.word_wrap != options.word_wrap {
            self.left = 0.0;
        }
        self.options = options;
    }

    /// The byte at the top, once the text stood still there.
    pub fn place(&self) -> u64 {
        self.kept
    }

    /// The text is out of sight: what can be read again is let go.
    pub fn rest(&mut self) {
        self.file.bytes.rest();
    }

    /// The columns the text has beside the numbers.
    pub(super) fn text_columns(&self) -> usize {
        self.width.saturating_sub(self.numbers.columns()).max(1)
    }

    fn lay_out(&mut self) {
        let columns = self.options.word_wrap.then(|| self.text_columns());
        self.window
            .lay_out(self.file.encoding, columns, self.height);
    }

    /// Does all that can be done now, and says what to ask for the rest.
    pub fn settle(&mut self, now: u64) -> Vec<TextAsk> {
        self.now = now;
        if self.find_bar.is_due(now) {
            self.find(false);
        }
        self.pull();
        self.lay_out();
        self.has_more = false;
        if self.failure.is_none() && !self.is_stalled {
            let work = self.loader.work(&mut self.file, &mut self.window);
            self.has_more = work == Work::More;
            if !self.loader.is_going() {
                self.is_shown = true;
                self.tries = TRIES;
            }
        }
        if let Some(end) = self.loader.reached.take() {
            self.follow.reached(end);
        }
        if self.is_shown {
            self.look();
        }
        if let Some((from, to)) = self.copying
            && self.failure.is_none()
            && let Ok(text) = copied(&mut self.file, from, to)
        {
            self.copying = None;
            self.asks.push(TextAsk::Copy(text));
        }
        self.find_bar.look(&self.search, now);
        self.keep_place();
        let ranges = self.file.bytes.asks().into_iter().map(TextAsk::Range);
        let mut asks = std::mem::take(&mut self.asks);
        asks.extend(ranges);
        asks.extend(self.scans.wishes(now).into_iter().map(|wish| match wish {
            ScanWish::Token => TextAsk::Token,
            ScanWish::Ask(id, ask) => TextAsk::Scan(id, ask),
            ScanWish::Cancel(id) => TextAsk::CancelScan(id),
        }));
        asks
    }

    /// What follows from the text that is seen now.
    fn look(&mut self) {
        let (start, end) = (self.file.start, self.file.end());
        self.numbers
            .look(&mut self.window, start, end, self.now, &mut self.scans);
        self.lay_out();
        self.marks
            .look(&self.search, &self.window, end, &mut self.scans);
        if self.follow.is_on() && !self.loader.is_going() && !self.loader.is_ending() {
            let is_at_end = self
                .loader
                .is_at(&self.file, &self.window, self.follow.shown());
            self.is_stalled &= is_at_end;
            if self.failure.is_none() && self.follow.asks(self.now, is_at_end) {
                self.file.bytes.refresh();
            }
        }
        self.left = self.left.min(self.most_left());
    }

    /// How far the text can be scrolled across.
    pub(super) fn most_left(&self) -> f64 {
        if self.options.word_wrap {
            return 0.0;
        }
        rows(self.window.widest().saturating_sub(self.text_columns()))
    }

    /// Moves the text while the pointer is dragged past its edge.
    fn pull(&mut self) {
        let Some((row, column)) = self.selection.dragged else {
            self.pull_due = None;
            return;
        };
        let past = row.min(0.0) + (row - self.height).max(0.0);
        if past == 0.0 {
            self.pull_due = None;
        } else if self.pull_due.is_none_or(|due| due <= self.now) {
            self.pull_due = Some(self.now + PULL_MS);
            self.window.scroll_by(past.clamp(-MOST_PULLED, MOST_PULLED));
            self.selection.drag(&self.window, row, column);
        }
    }

    fn keep_place(&mut self) {
        if !self.is_shown || self.loader.is_going() {
            return;
        }
        if self.window.top() != self.seen {
            self.seen = self.window.top();
            self.rest_due = Some(self.now + REST_MS);
        }
        if self.rest_due.take_if(|due| *due <= self.now).is_some() {
            self.kept = self.seen;
        }
    }

    /// When [`Self::settle`] has something to do without an answer or an act of the user.
    pub fn next_wake(&self) -> Option<u64> {
        let is_quiet = self.failure.is_none() && self.is_shown && !self.loader.is_going();
        let follow = self
            .follow
            .due()
            .filter(|_| is_quiet && !self.loader.is_ending());
        [
            self.has_more.then_some(self.now),
            follow,
            self.numbers.due().filter(|_| self.is_shown),
            self.find_bar.due(),
            self.pull_due,
            self.rest_due.filter(|_| is_quiet),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(super) fn find(&mut self, back: bool) {
        self.find_bar.take(&mut self.search, &mut self.scans);
        let is_seen = |found: &TextMatch| {
            let below = self.window.below_top(found.byte);
            below.is_some_and(|below| below >= 0.0 && below < self.window.height)
        };
        let last = self.search.last().filter(is_seen);
        let place = last.map_or(self.window.top(), |last| last.byte);
        let mut searched = Searched {
            encoding: self.file.encoding,
            end: self.file.end(),
            scans: &mut self.scans,
        };
        self.search.find(back, place, &mut searched);
    }

    /// Brings a match into view.
    pub(super) fn show_found(&mut self, found: TextMatch) {
        let is_loaded = (self.window.from()..self.window.to()).contains(&found.byte);
        let below = self
            .window
            .below_top(found.byte)
            .filter(|_| is_loaded && !self.loader.is_going());
        let height = self.window.height;
        match below {
            None => self.loader.go_to(Target {
                byte: found.byte,
                fraction: FOUND_AT,
            }),
            // The last row may be cut by the edge.
            Some(below) if below < 0.0 || below > height * 0.9 => {
                self.loader.stay();
                self.window.show_at(found.byte, height * FOUND_AT);
            }
            Some(_) => {}
        }
        self.show_across(found);
    }

    /// Scrolls across when a loaded match is out of sight there.
    fn show_across(&mut self, found: TextMatch) {
        let Some((block, row)) = self.window.row_of(found.byte) else {
            return;
        };
        let Some(laid) = self.window.blocks.get(block) else {
            return;
        };
        let begins = laid.place(row);
        let columns = |to| rows(columns_of(laid.block.slice(begins, to), self.file.encoding));
        let (from, to) = (columns(found.byte), columns(found.byte + found.bytes));
        let width = rows(self.text_columns());
        if from < self.left || to > self.left + width {
            let left = from - (width * FOUND_AT).min((width - (to - from)).max(0.0));
            self.left = left.clamp(0.0, self.most_left().max(0.0));
        }
    }

    /// The file is another one: nothing that is known of it holds.
    pub(super) fn replaced(&mut self) {
        self.search.clear(&mut self.scans);
        self.numbers
            .switch(self.options.line_numbers, &mut self.scans);
        self.line_bar.end(&mut self.scans);
        self.selection.clear();
        self.copying = None;
        self.is_end_wanted = false;
        self.is_stalled = false;
        if self.follow.is_on() {
            self.follow.anew();
            self.loader.open(Target::END);
        } else if self.loader.is_opening() && self.tries > 1 {
            // It changed while it was read.
            self.tries -= 1;
        } else {
            self.failure = Some(Failure::Changed);
        }
    }

    pub(super) fn retry(&mut self) {
        self.is_stalled = false;
        if self.failure.take() == Some(Failure::Changed) {
            self.loader.open(Target::top(self.window.top()));
        }
    }
}
