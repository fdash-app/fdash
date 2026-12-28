//! A text as a drawing shows it: one view of it, with its keys, following a file, what a plugin asks of it, and what is said
//! beside it. The other layers need nothing of it.

mod acts;
mod answers;
mod element;
mod find_bar;
mod follow;
mod long;
mod options;
mod said;
mod show;

pub use acts::{KeyDone, Scroll, TextAct};
pub use options::TextOptions;
pub use said::{Said, SaidKey, SaidValue};

use crate::reader::{EncodingAsk, RangeAsk, ReaderAsk, ScanAsk, TextEncoding, TextMatch};
use crate::text::{Text, ViewKey};
use crate::view::{Copied, LoadedBlock, OpenView, Show, Spot, TextView};
use element::Element;
use find_bar::FindBar;
use follow::Follow;

/// What the app shall do for a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAsk {
    Range(RangeAsk),
    /// The token for the scans.
    Token,
    Scan(u64, ScanAsk),
    CancelScan(u64),
    /// How the core reads the file.
    Encoding(EncodingAsk),
    Copy(String),
}

impl From<ReaderAsk> for TextAsk {
    fn from(ask: ReaderAsk) -> Self {
        match ask {
            ReaderAsk::Range(ask) => Self::Range(ask),
            ReaderAsk::Token => Self::Token,
            ReaderAsk::Scan(id, ask) => Self::Scan(id, ask),
            ReaderAsk::CancelScan(id) => Self::CancelScan(id),
            ReaderAsk::Encoding(ask) => Self::Encoding(ask),
        }
    }
}

#[derive(Debug)]
pub struct TextViewer {
    text: Text,
    key: ViewKey,
    follow: Follow,
    find_bar: FindBar,
    options: TextOptions,
    /// The user is choosing the encoding, so the choice stays, whatever comes of it.
    is_encoding_open: bool,
    /// Something is said until something else is.
    news: Option<SaidKey>,
    /// What a plugin asked for and is told of the text, as an element of a described screen.
    element: Element,
    now: u64,
}

impl TextViewer {
    /// Shows the text from the byte `place` on.
    pub fn new(place: u64, options: TextOptions, now: u64) -> Self {
        Self::of(Text::new(), place, options, now)
    }

    /// Shows a text from memory; see [`Text::own`].
    pub fn own(place: u64, options: TextOptions, now: u64) -> Self {
        Self::of(Text::own(), place, options, now)
    }

    fn of(mut text: Text, place: u64, options: TextOptions, now: u64) -> Self {
        let key = text.open(place, now);
        text.at(&key).set_line_numbers(options.line_numbers);
        text.cut_lines_after(options.break_lines_after);
        Self {
            text,
            key,
            follow: Follow::default(),
            find_bar: FindBar::default(),
            options,
            news: None,
            is_encoding_open: false,
            element: Element::default(),
            now,
        }
    }

    fn view(&self) -> &TextView {
        self.text.view(&self.key)
    }

    fn at(&mut self) -> OpenView<'_> {
        self.text.at(&self.key)
    }

    /// It is `now`: what is done next counts its time from here, not from when it last settled.
    pub fn pass(&mut self, now: u64) {
        self.now = now;
    }

    pub fn set_options(&mut self, options: TextOptions) {
        self.at().set_line_numbers(options.line_numbers);
        self.text.cut_lines_after(options.break_lines_after);
        self.options = options;
    }

    pub fn options(&self) -> TextOptions {
        self.options
    }

    /// The text goes out of sight: its place is kept at once, and what can be read again is let go.
    pub fn rest(&mut self) {
        self.text.rest();
        self.follow.rest();
    }

    /// Does all that can be done now, and says what to ask for the rest.
    pub fn settle(&mut self, now: u64) -> Vec<TextAsk> {
        self.now = now;
        self.search_again();
        if self.find_bar.is_due(now) {
            self.find(false);
        }
        if self.view().is_going() {
            // Who follows a file that is away for a moment, and goes elsewhere, waits for that place.
            self.at().pause(false);
        }
        self.text.settle(now);
        self.go_on_following();
        self.find_bar.look(self.view().is_searching(), now);
        self.look_for_news();
        let copied = self.at().take_copied().map(TextAsk::Copy);
        let mut asks: Vec<_> = copied.into_iter().collect();
        asks.extend(self.text.asks(now).into_iter().map(TextAsk::from));
        asks
    }

    fn go_on_following(&mut self) {
        if let Some(end) = self.at().take_reached() {
            self.follow.reached(end);
        }
        if !self.follow.is_on() || !self.view().is_quiet() || self.view().is_ending() {
            return;
        }
        let is_at_end = self.view().is_at(self.follow.shown());
        if !is_at_end {
            self.at().pause(false);
        }
        if self.follow.asks(self.now, is_at_end) {
            self.text.refresh();
        }
    }

    /// When [`Self::settle`] has something to do without an answer or an act of the user.
    pub fn next_wake(&self) -> Option<u64> {
        let is_followed = self.view().is_quiet() && !self.view().is_ending();
        let follow = self.follow.due().filter(|_| is_followed);
        let own = [follow, self.find_bar.due(), self.element.counting.due()];
        let own = own.into_iter().flatten();
        own.chain(self.text.next_wake()).min()
    }

    /// The byte at the top, once the text stood still there.
    pub fn place(&self) -> u64 {
        self.view().place()
    }

    /// The bytes that are seen, as the drawing said last.
    pub fn seen(&self) -> (u64, u64) {
        self.view().seen()
    }

    /// Whether the file is small enough to be loaded whole, so the drawing knows how high it is.
    pub fn is_whole(&self) -> bool {
        self.text.is_small()
    }

    /// Whether the first loaded line is the first of the file.
    pub fn has_beginning(&self) -> bool {
        self.text.has_beginning(&self.key)
    }

    /// What the drawing has to bring into view, said once.
    pub fn take_show(&mut self) -> Option<Show> {
        self.at().take_show()
    }

    pub fn blocks(&self) -> impl Iterator<Item = &LoadedBlock> {
        self.view().blocks()
    }

    /// How many lines of the file begin before a block, when numbers are shown and it is known.
    pub fn lines_before(&self, block: &LoadedBlock) -> Option<u64> {
        self.view().lines_before(block)
    }

    /// How many columns the numbers take; 0 without them.
    pub fn number_columns(&self) -> usize {
        self.view().number_columns()
    }

    pub fn encoding(&self) -> TextEncoding {
        self.view().encoding()
    }

    /// The lines of a block, for a drawing that has another text of it.
    pub fn lines_of(&self, id: u64) -> Option<String> {
        self.view().lines_of(id)
    }

    /// The block with a byte and where it is there; the end of the loaded text for one behind it.
    pub fn spot_of(&self, byte: u64) -> Option<(u64, Spot)> {
        self.view().spot_of(byte)
    }

    pub fn byte_of(&self, block: u64, spot: Spot) -> Option<u64> {
        self.view().byte_of(block, spot)
    }

    /// The selected bytes.
    pub fn selected(&self) -> Option<(u64, u64)> {
        self.view().selected()
    }

    /// The match gone to, and those near the view.
    pub fn marked(&self) -> (Option<TextMatch>, &[TextMatch]) {
        self.view().marked()
    }

    /// The selected text for a drawing that copies at once; a failure is said.
    pub fn copied(&mut self) -> Option<String> {
        match self.at().copied() {
            Copied::Nothing => {}
            Copied::Text(text) => return Some(text),
            Copied::TooMuch => self.tell(SaidKey::TooMuchToCopy),
            // Its bytes are asked for now.
            Copied::NotYet => self.tell(SaidKey::CopyAgain),
        }
        None
    }

    /// Asks for what is selected to be copied.
    pub fn copy(&mut self) {
        if !self.at().copy() {
            self.tell(SaidKey::TooMuchToCopy);
        }
    }

    /// Something is said until something is selected.
    fn tell(&mut self, news: SaidKey) {
        self.news = Some(news);
    }
}
