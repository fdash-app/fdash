//! One look at a text: which part of it is loaded and seen, where it stands, its line numbers, what is searched and
//! selected in it. It says what is so, not in words, and knows no keys, panels or buttons. Places are bytes of the file.
//! What it does with the text goes through [`OpenView`], which has the reader beside it.

mod answers;
mod finding;
mod going;
mod line_search;
mod loaded;
mod loader;
mod marks;
mod numbers;
mod places;
mod positions;
mod search;
mod selection;

pub use line_search::LineState;
pub use loaded::{LoadedBlock, Show, Target};
pub use numbers::TopLine;
pub use places::{Copied, Spot, lines_of};
pub(crate) use positions::target_of;
pub use search::{MatchCount, SearchState};
pub(crate) use selection::MOST_COPIED;

use std::ops::{Deref, DerefMut};

use crate::reader::{TextEncoding, TextReader, WhyNotRead};
use line_search::LineSearch;
use loaded::Loaded;
use loader::{Loader, Work};
use marks::FoundMarks;
use numbers::LineNumbers;
use search::Search;
use selection::{Copying, Selection};

/// How long the text has to stand still until its place is kept.
const REST_MS: u64 = 500;
const TRIES: u32 = 3;

/// Why nothing more is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewFailure {
    /// The file is another one now.
    Changed,
    NotRead(WhyNotRead),
}

#[derive(Debug)]
pub struct TextView {
    loaded: Loaded,
    loader: Loader,
    numbers: LineNumbers,
    search: Search,
    marks: FoundMarks,
    line_search: LineSearch,
    selection: Selection,
    copying: Copying,
    /// Where the thumb of the bar of the file is held.
    held: Option<f64>,
    failure: Option<ViewFailure>,
    /// Nothing is read for now, though nothing failed for good.
    is_paused: bool,
    is_shown: bool,
    tries: u32,
    /// A place at or behind the known end is wanted: how large the file is now is asked first.
    wanted: Option<Target>,
    now: u64,
    has_more: bool,
    /// The place last seen, when it is kept, and the kept one.
    seen: u64,
    rest_due: Option<u64>,
    kept: u64,
}

/// A view of a [`crate::Text`] with the reader of that text, for all that needs both.
#[derive(Debug)]
pub struct OpenView<'a> {
    pub(crate) view: &'a mut TextView,
    pub(crate) reader: &'a mut TextReader,
}

impl Deref for OpenView<'_> {
    type Target = TextView;

    fn deref(&self) -> &TextView {
        self.view
    }
}

impl DerefMut for OpenView<'_> {
    fn deref_mut(&mut self) -> &mut TextView {
        self.view
    }
}

impl TextView {
    /// Shows the text from the byte `place` on.
    pub(crate) fn new(place: u64, now: u64) -> Self {
        let mut view = Self {
            loaded: Loaded::default(),
            loader: Loader::default(),
            numbers: LineNumbers::default(),
            search: Search::default(),
            marks: FoundMarks::default(),
            line_search: LineSearch::default(),
            selection: Selection::default(),
            copying: Copying::default(),
            held: None,
            failure: None,
            is_paused: false,
            is_shown: false,
            tries: TRIES,
            wanted: None,
            now,
            has_more: false,
            seen: place,
            rest_due: None,
            kept: place,
        };
        view.loader.open(Target::top(place));
        view
    }

    fn keep_place(&mut self) {
        if !self.is_shown || self.loader.is_going() {
            return;
        }
        if self.loaded.seen.0 != self.seen {
            self.seen = self.loaded.seen.0;
            self.rest_due = Some(self.now + REST_MS);
        }
        if self.rest_due.take_if(|due| *due <= self.now).is_some() {
            self.kept = self.seen;
        }
    }

    /// When [`crate::Text::settle`] has something to do without an answer or an act of the user.
    pub fn next_wake(&self) -> Option<u64> {
        let more = self.has_more.then_some(self.now);
        let number = self.numbers.due().filter(|_| self.is_shown);
        let rest = self.rest_due.filter(|_| self.is_quiet());
        [more, number, rest].into_iter().flatten().min()
    }

    /// It goes out of sight: its place is kept at once.
    pub fn rest(&mut self) {
        if self.is_shown && !self.loader.is_going() {
            self.seen = self.loaded.seen.0;
            self.kept = self.seen;
            self.rest_due = None;
        }
        // Nobody will say that a finger left it, or that the bar was let go.
        self.loaded.is_touched = false;
        self.held = None;
    }

    /// The byte at the top, once the text stood still there.
    pub fn place(&self) -> u64 {
        self.kept
    }

    /// The bytes that are seen, as the drawing said last.
    pub fn seen(&self) -> (u64, u64) {
        self.loaded.seen
    }

    /// Whether some of the text is there to be seen.
    pub fn is_shown(&self) -> bool {
        self.is_shown
    }

    /// Whether it is shown and stands where it was gone to.
    pub fn is_quiet(&self) -> bool {
        self.failure.is_none() && self.is_shown && !self.loader.is_going()
    }

    pub fn failure(&self) -> Option<&ViewFailure> {
        self.failure.as_ref()
    }

    /// Whether some of the loaded bytes are no text.
    pub fn has_broken(&self) -> bool {
        self.loaded.has_broken()
    }

    /// What the loaded text is decoded with.
    pub fn encoding(&self) -> TextEncoding {
        self.loaded.encoding()
    }

    /// The number of the line at the top, or how far counting is; nothing while the numbers are off.
    pub fn top_line(&self) -> Option<TopLine> {
        self.numbers.top(&self.loaded)
    }

    /// How many columns the numbers take; 0 without them.
    pub fn number_columns(&self) -> usize {
        self.numbers.columns()
    }

    /// What the drawing has to bring into view, said once.
    pub fn take_show(&mut self) -> Option<Show> {
        let show = self.loaded.show.take();
        if show.is_some() {
            self.line_search.moved();
        }
        show
    }
}

impl OpenView<'_> {
    /// Does all that can be done now; what is missing for the rest is wished of the reader.
    pub(crate) fn settle(&mut self, now: u64) {
        self.view.now = now;
        self.view.has_more = false;
        if self.view.failure.is_none() && !self.view.is_paused {
            let work = self
                .view
                .loader
                .work(&mut self.reader.file, &mut self.view.loaded);
            self.view.has_more = work == Work::More;
            if !self.view.loader.is_going() {
                self.view.is_shown = true;
                self.view.tries = TRIES;
            }
        }
        if self.view.is_shown {
            let (start, end) = (self.reader.start(), self.reader.end());
            self.view.numbers.look(
                &mut self.view.loaded,
                start,
                end,
                now,
                &mut self.reader.scans,
            );
            self.view.marks.look(
                &self.view.search,
                &self.view.loaded,
                end,
                &mut self.reader.scans,
            );
        }
        if self.view.failure.is_none() {
            self.view.copying.go_on(&mut self.reader.file);
        }
        self.view.keep_place();
    }

    pub fn set_line_numbers(&mut self, is_on: bool) {
        if self.view.numbers.is_on != is_on {
            self.view.numbers.switch(is_on, &mut self.reader.scans);
        }
    }
}
