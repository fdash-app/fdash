//! A text in a tab: joins what is read of it, the search, the numbers and the following, and says what to ask next.

use crate::bytes::RangeAsk;
use crate::file::TextFile;
use crate::find_bar::FindBar;
use crate::follow::Follow;
use crate::line_bar::LineBar;
use crate::loader::{Loader, Target, Work};
use crate::marks::FoundMarks;
use crate::numbers::LineNumbers;
use crate::options::{TextOption, TextOptions};
use crate::scans::{ScanAsk, ScanWish, Scans};
use crate::search::Search;
use crate::selection::{Selection, copied};
use crate::grid::Grid;
use crate::layout::{Fit, Layout};
use crate::viewer_acts::TextAxis;
use crate::window::{TextWindow, rows};

/// How long the text has to stand still until its place is kept with the tab.
const REST_MS: u64 = 500;
const TRIES: u32 = 3;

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

/// `L` is how its drawing lays lines out.
#[derive(Debug)]
pub struct TextViewer<L = Grid> {
    pub(super) file: TextFile,
    pub(super) window: TextWindow<L>,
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
    /// The place last seen, when it is kept, and the kept one.
    seen: u64,
    rest_due: Option<u64>,
    kept: u64,
}

impl<L: Layout> TextViewer<L> {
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

    /// The drawing has another width or font: nothing it said of the text holds.
    pub fn laid_anew(&mut self) {
        self.window.lay_again();
    }

    /// The columns the text has beside the numbers.
    pub(super) fn text_columns(&self) -> usize {
        self.width.saturating_sub(self.numbers.columns()).max(1)
    }

    fn lay_out(&mut self) {
        let fit = Fit {
            wraps: self.options.word_wrap,
            columns: self.text_columns(),
            numbers: self.numbers.columns(),
        };
        self.window.lay_out(self.file.encoding, fit, self.height);
    }

    /// Does all that can be done now, and says what to ask for the rest.
    pub fn settle(&mut self, now: u64) -> Vec<TextAsk> {
        self.now = now;
        if self.find_bar.is_due(now) {
            self.find(false);
        }
        L::pull(self);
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
        (self.window.widest() - rows(self.text_columns())).max(0.0)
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
            self.window.layout.pull_due(),
            self.rest_due.filter(|_| is_quiet),
        ]
        .into_iter()
        .flatten()
        .min()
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
