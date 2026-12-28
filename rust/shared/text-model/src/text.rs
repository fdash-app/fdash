//! One text and all views of it. It hands on what the core answers to every view, so nobody has to do it, and a view that
//! is closed leaves no question behind.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use crate::reader::{
    Charset, CoreFailure, News, RangeAnswer, ReaderAsk, ScanAnswer, ScanProgress, Scanned,
    TextEncoding, TextReader,
};
use crate::view::{OpenView, TextView};

/// Names a view of a [`Text`]. There is one for each view and closing takes it, so it always names one that is open.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViewKey(u64);

#[derive(Debug)]
pub struct Text {
    reader: TextReader,
    views: BTreeMap<u64, TextView>,
    /// Stands for the view of a key that is of another text.
    nobody: TextView,
    last_key: u64,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            reader: TextReader::new(),
            views: BTreeMap::new(),
            nobody: TextView::new(0, 0),
            last_key: 0,
        }
    }
}

impl Text {
    pub fn new() -> Self {
        Self::default()
    }

    /// A text from memory instead of a file. Who holds it answers the questions, and says with [`Self::replace`] when it is
    /// another one.
    pub fn own() -> Self {
        Self {
            reader: TextReader::own(),
            ..Self::default()
        }
    }

    /// The text is another one now, whatever its size: every view shows it anew where it stands, and what it searched
    /// and selected ends.
    pub fn replace(&mut self) {
        self.reader.file.replace();
        self.each(|mut view| view.reopen());
    }

    /// Reads the text in this encoding, or in the one its bytes tell, and shows it anew in every view as [`Self::replace`]
    /// does. `false` when it is read so already.
    pub fn read_as(&mut self, encoding: Option<TextEncoding>) -> bool {
        let is_new = self.reader.file.read_as(encoding);
        if is_new {
            self.each(|mut view| view.reopen());
        }
        is_new
    }

    /// The encoding that was chosen for it.
    pub fn chosen_encoding(&self) -> Option<TextEncoding> {
        self.reader.file.chosen()
    }

    /// Whether its bytes are in no encoding that can be told for sure: the core said the likeliest.
    pub fn is_guessed(&self) -> bool {
        self.chosen_encoding().is_none() && Charset::of(self.encoding()).is_none()
    }

    /// Lines are cut only when they have more bytes than this, or than usual. What is loaded is cut anew, and every view stays where it is.
    pub fn cut_lines_after(&mut self, bytes: Option<NonZeroUsize>) {
        if self.reader.file.cut_lines_after(bytes) {
            self.each(|mut view| view.load_again());
        }
    }

    /// Opens a view that shows the text from the byte `place` on.
    pub fn open(&mut self, place: u64, now: u64) -> ViewKey {
        self.last_key += 1;
        self.views.insert(self.last_key, TextView::new(place, now));
        ViewKey(self.last_key)
    }

    /// How a view is now.
    pub fn view(&self, key: &ViewKey) -> &TextView {
        self.views.get(&key.0).unwrap_or(&self.nobody)
    }

    /// A view to do something with.
    pub fn at(&mut self, key: &ViewKey) -> OpenView<'_> {
        OpenView {
            view: self.views.get_mut(&key.0).unwrap_or(&mut self.nobody),
            reader: &mut self.reader,
        }
    }

    /// Nobody looks at this view any more: what it asked the core is cancelled with the next [`Self::asks`].
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the key ends with the view it names"
    )]
    pub fn close(&mut self, key: ViewKey) {
        if let Some(mut view) = self.views.remove(&key.0) {
            let mut view = OpenView {
                view: &mut view,
                reader: &mut self.reader,
            };
            view.end_scans();
        }
    }

    /// Nobody looks at the text any more: the scans that run for it, which the core has to end.
    ///
    /// The text does no I/O, so its end stops nothing by itself. The rule for every holder: the source that carries its
    /// questions belongs to the text and aborts all its own requests when the text ends, as the `TextSource` of the web
    /// app does in `end()`. A holder without such a source ends these scans.
    #[must_use = "the core goes on with them otherwise"]
    pub fn end(mut self) -> Vec<u64> {
        self.each(|mut view| view.end_scans());
        let asks = self.reader.asks(0).into_iter();
        let cancelled = asks.filter_map(|ask| match ask {
            ReaderAsk::CancelScan(scan) => Some(scan),
            _ => None,
        });
        cancelled.collect()
    }

    fn each(&mut self, mut act: impl FnMut(OpenView<'_>)) {
        for view in self.views.values_mut() {
            act(OpenView {
                view,
                reader: &mut self.reader,
            });
        }
    }

    /// Does all that can be done now in every view.
    pub fn settle(&mut self, now: u64) {
        self.each(|mut view| view.settle(now));
    }

    /// What was wished since the last call.
    pub fn asks(&mut self, now: u64) -> Vec<ReaderAsk> {
        self.reader.asks(now)
    }

    /// When [`Self::settle`] has something to do without an answer or an act of the user.
    pub fn next_wake(&self) -> Option<u64> {
        self.views.values().filter_map(TextView::next_wake).min()
    }

    /// Takes bytes, or why they did not come, and says what that told of the file.
    pub fn ranged(&mut self, id: u64, answer: Result<RangeAnswer, String>) -> News {
        let news = self.reader.ranged(id, answer);
        self.each(|mut view| view.told(&news));
        news
    }

    /// Takes how the text is read, or why the core did not say it.
    pub fn told_encoding(&mut self, id: u64, answer: Result<Charset, String>) {
        let news = self.reader.told_encoding(id, answer);
        self.each(|mut view| view.told(&news));
    }

    /// Takes the token of the scans with its life in seconds, or why there is none: then the scans that wait for it have
    /// failed.
    pub fn token(&mut self, answer: Result<(String, u64), String>, now: u64) {
        match answer {
            Ok((token, seconds)) => self.reader.token(token, seconds, now),
            Err(why) => {
                for scan in self.reader.no_token() {
                    self.hand_on(scan, &Err(why.clone()));
                }
            }
        }
    }

    /// How far a scan is.
    pub fn progressed(&mut self, scan: u64, progress: ScanProgress) {
        self.each(|mut view| view.progressed(scan, progress));
    }

    /// Takes the answer to a scan; `false` when nobody waits for it, or when it failed and is asked once more.
    pub fn scanned(&mut self, scan: u64, answer: Result<ScanAnswer, CoreFailure>) -> bool {
        let is_changed = answer.as_ref().is_err_and(CoreFailure::is_changed);
        let answer = self.reader.scanned(scan, answer);
        if is_changed && answer.is_some() {
            // Whoever sees the text of the file before has to hear that it is another one.
            self.reader.refresh();
        }
        if let Some(answer) = &answer {
            self.hand_on(scan, answer);
        }
        answer.is_some()
    }

    fn hand_on(&mut self, scan: u64, answer: &Scanned) {
        self.each(|mut view| view.scanned(scan, answer.clone()));
    }

    /// Asks how large the file is now; the answer is [`News::Refreshed`].
    pub fn refresh(&mut self) {
        self.reader.refresh();
    }

    /// Nobody sees any of its views: their places are kept at once, and what can be read again is let go.
    pub fn rest(&mut self) {
        self.views.values_mut().for_each(TextView::rest);
        self.reader.rest();
    }

    pub fn encoding(&self) -> TextEncoding {
        self.reader.encoding()
    }

    pub fn is_binary(&self) -> bool {
        self.reader.is_binary()
    }

    /// Where the text begins, behind a byte order mark.
    pub fn start(&self) -> u64 {
        self.reader.start()
    }

    /// The size of the file as far as it is known.
    pub fn end_of_file(&self) -> u64 {
        self.reader.end()
    }

    /// Whether it is small enough to be loaded whole.
    pub fn is_small(&self) -> bool {
        self.reader.is_small()
    }

    /// Whether the first loaded line of a view is the first of the text.
    pub fn has_beginning(&self, key: &ViewKey) -> bool {
        self.view(key).has_beginning(&self.reader)
    }

    /// Where a view stands in the file: exactly 0 at the beginning and 1 at the end.
    pub fn position(&self, key: &ViewKey) -> f64 {
        self.view(key).position(&self.reader)
    }
}
