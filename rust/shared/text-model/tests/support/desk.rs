//! Views of one text without a viewer around them.

use fdash_text_model::{
    CoreFailure, MatchCount, OpenView, Query, ReaderAsk, ScanAsk, ScanProgress, ScanQuestion,
    SearchState, Text, TextView, ViewKey,
};

use super::TestFile;

pub(crate) const HALF: ScanProgress = ScanProgress::Read { read: 1, of: 2 };

/// Views of one text, and its core. What a view shows is the row it was told to bring into view.
pub(crate) struct Desk {
    pub(crate) file: TestFile,
    pub(crate) text: Text,
    pub(crate) keys: Vec<ViewKey>,
    /// Scans are not answered but kept here.
    pub(crate) held: Option<Vec<(u64, ScanAsk)>>,
    pub(crate) asked: Vec<ScanQuestion>,
    pub(crate) cancelled: Vec<u64>,
    pub(crate) broken: Option<&'static str>,
}

impl Desk {
    pub(crate) fn of(file: TestFile, places: &[u64]) -> Self {
        Self::over(Text::new(), file, places)
    }

    pub(crate) fn over(mut text: Text, file: TestFile, places: &[u64]) -> Self {
        let keys = places.iter().map(|place| text.open(*place, 0)).collect();
        let mut desk = Self {
            file,
            text,
            keys,
            held: None,
            asked: Vec::new(),
            cancelled: Vec::new(),
            broken: None,
        };
        desk.settle();
        for (key, place) in desk.keys.iter().zip(places) {
            desk.text.at(key).see(*place, place + 4);
        }
        desk
    }

    pub(crate) fn view(&self, index: usize) -> &TextView {
        self.text.view(&self.keys[index])
    }

    pub(crate) fn at(&mut self, index: usize) -> OpenView<'_> {
        self.text.at(&self.keys[index])
    }

    pub(crate) fn views(&self) -> impl Iterator<Item = &TextView> {
        self.keys.iter().map(|key| self.text.view(key))
    }

    pub(crate) fn each(&mut self, mut act: impl FnMut(OpenView<'_>)) {
        for key in &self.keys {
            act(self.text.at(key));
        }
    }

    pub(crate) fn settle(&mut self) {
        for _ in 0..1_000 {
            self.text.settle(0);
            let end = self.text.end_of_file();
            self.each(|mut view| {
                if let Some(show) = view.take_show() {
                    let byte = show.target.byte.min(end);
                    view.see(byte, byte + 4);
                }
            });
            let asks = self.text.asks(0);
            let is_done = asks.is_empty();
            for ask in asks {
                self.answer(ask);
            }
            if is_done && self.views().all(TextView::is_quiet) {
                return;
            }
        }
        panic!("it never settles");
    }

    /// Answers what is asked, though no view goes on by itself.
    pub(crate) fn settle_asked(&mut self) {
        loop {
            let asks = self.text.asks(0);
            if asks.is_empty() {
                return;
            }
            for ask in asks {
                self.answer(ask);
            }
        }
    }

    pub(crate) fn answer(&mut self, ask: ReaderAsk) {
        match ask {
            ReaderAsk::Range(ask) => {
                let answer = self.file.read(ask.from, ask.to);
                self.text.ranged(ask.id, Ok(answer));
            }
            ReaderAsk::Encoding(ask) => {
                let answer = self.file.told(ask);
                self.text.told_encoding(ask.id, Ok(answer));
            }
            ReaderAsk::Token => self.text.token(Ok(("token".to_owned(), 3600)), 0),
            ReaderAsk::Scan(id, ask) => {
                self.asked.push(ask.question.clone());
                match &mut self.held {
                    Some(held) => held.push((id, ask)),
                    None => self.answer_scan(id, &ask),
                }
            }
            ReaderAsk::CancelScan(id) => self.cancelled.push(id),
        }
    }

    fn answer_scan(&mut self, id: u64, ask: &ScanAsk) {
        let answer = match self.broken {
            Some(why) => Err(CoreFailure {
                code: "IO_ERROR".to_owned(),
                message: why.to_owned(),
                reason: String::new(),
            }),
            None => Ok(self.file.scan(ask)),
        };
        self.text.scanned(id, answer);
    }

    /// Answers the first of what is held.
    pub(crate) fn release_one(&mut self) {
        let (id, ask) = self.held.as_mut().unwrap().remove(0);
        self.answer_scan(id, &ask);
        self.settle();
    }

    /// The first of what is held is answered after the others.
    pub(crate) fn first_comes_last(&mut self) {
        self.held.as_mut().unwrap().rotate_left(1);
    }

    /// Says how far the first of what is held is.
    pub(crate) fn progress(&mut self) {
        let id = self.held.as_ref().unwrap()[0].0;
        self.text.progressed(id, HALF);
    }

    pub(crate) fn look_for(&mut self, text: &str, match_case: bool) {
        let query = Query {
            text: text.to_owned(),
            match_case,
        };
        self.at(0).look_for(query);
    }

    pub(crate) fn find(&mut self, back: bool) {
        self.at(0).find(back);
        self.settle();
    }

    pub(crate) fn find_nth(&mut self, number: u64) {
        self.at(0).find_nth(number);
        self.settle();
    }

    pub(crate) fn stop(&mut self) {
        self.at(0).stop_search();
        self.settle();
    }

    pub(crate) fn found(&self) -> Option<u64> {
        self.view(0).found().map(|found| found.byte)
    }

    pub(crate) fn state(&self) -> &SearchState {
        self.view(0).search_state()
    }

    /// The byte of the match gone to, its number and how many there are.
    pub(crate) fn known(&self) -> (Option<u64>, Option<u64>, u64) {
        match self.state() {
            SearchState::Found(MatchCount::Known { all, number }) => (self.found(), *number, *all),
            state => panic!("{state:?}"),
        }
    }

    /// How often all were counted.
    pub(crate) fn counted(&self) -> usize {
        let counts = |asked: &&ScanQuestion| matches!(asked, ScanQuestion::Counts(_));
        self.asked.iter().filter(counts).count()
    }
}
