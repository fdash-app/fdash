//! Views of one text without a viewer around them.

use fdash_text_model::{
    CoreFailure, MatchCount, Query, RangeAnswer, ReaderAsk, ScanAsk, ScanProgress, ScanQuestion,
    SearchState, TextReader, TextView,
};

use super::TestFile;

pub(crate) const HALF: ScanProgress = ScanProgress::Read { read: 1, of: 2 };

/// Views of one text, and its core. What a view shows is the row it was told to bring into view.
pub(crate) struct Desk {
    pub(crate) file: TestFile,
    pub(crate) reader: TextReader,
    pub(crate) views: Vec<TextView>,
    /// Scans are not answered but kept here.
    pub(crate) held: Option<Vec<(u64, ScanAsk)>>,
    pub(crate) asked: Vec<ScanQuestion>,
    pub(crate) cancelled: Vec<u64>,
    pub(crate) broken: Option<&'static str>,
}

impl Desk {
    pub(crate) fn of(file: TestFile, places: &[u64]) -> Self {
        let mut desk = Self {
            file,
            reader: TextReader::new(),
            views: places
                .iter()
                .map(|place| TextView::new(*place, 0))
                .collect(),
            held: None,
            asked: Vec::new(),
            cancelled: Vec::new(),
            broken: None,
        };
        desk.settle();
        for (view, place) in desk.views.iter_mut().zip(places) {
            view.see(*place, place + 4);
        }
        desk
    }

    pub(crate) fn settle(&mut self) {
        for _ in 0..1_000 {
            for view in &mut self.views {
                view.settle(&mut self.reader, 0);
                if let Some(show) = view.take_show() {
                    let byte = show.target.byte.min(self.reader.end());
                    view.see(byte, byte + 4);
                }
            }
            let asks = self.reader.asks(0);
            let is_done = asks.is_empty();
            for ask in asks {
                self.answer(ask);
            }
            if is_done && self.views.iter().all(TextView::is_quiet) {
                return;
            }
        }
        panic!("it never settles");
    }

    /// Answers what is asked, though no view goes on by itself.
    pub(crate) fn settle_asked(&mut self) {
        loop {
            let asks = self.reader.asks(0);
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
                self.range(ask.id, Ok(answer));
            }
            ReaderAsk::Token => self.reader.token("token".to_owned(), 3600, 0),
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

    /// Hands on an answer, and what it tells of the file to every view.
    pub(crate) fn range(&mut self, id: u64, answer: Result<RangeAnswer, String>) {
        let news = self.reader.ranged(id, answer);
        for view in &mut self.views {
            view.told(&news, &mut self.reader);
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
        let Some(answer) = self.reader.scanned(id, answer) else {
            return;
        };
        for view in &mut self.views {
            view.scanned(id, answer.clone(), &mut self.reader);
        }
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
        for view in &mut self.views {
            view.progressed(id, HALF, &self.reader);
        }
    }

    pub(crate) fn look_for(&mut self, text: &str, match_case: bool) {
        let query = Query {
            text: text.to_owned(),
            match_case,
        };
        self.views[0].look_for(query, &mut self.reader);
    }

    pub(crate) fn find(&mut self, back: bool) {
        self.views[0].find(back, &mut self.reader);
        self.settle();
    }

    pub(crate) fn find_nth(&mut self, number: u64) {
        self.views[0].find_nth(number, &mut self.reader);
        self.settle();
    }

    pub(crate) fn stop(&mut self) {
        self.views[0].stop_search(&mut self.reader);
        self.settle();
    }

    pub(crate) fn found(&self) -> Option<u64> {
        self.views[0].found().map(|found| found.byte)
    }

    pub(crate) fn state(&self) -> &SearchState {
        self.views[0].search_state()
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
