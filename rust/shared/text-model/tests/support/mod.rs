//! A file and its core in memory, and a drawing in which each line of a text is one row.

#![allow(
    dead_code,
    clippy::panic,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::allow_attributes,
    reason = "a test may fail loudly, and none uses all of this"
)]

pub(crate) mod desk;
pub(crate) mod encodings;

use fdash_contracts::{ScreenTextAct, ScreenTextActGoToLine, ScreenTextSearch};
use fdash_text_model::{
    CoreFailure, Counts, CountsPart, EncodingQuestion, FoundLine, KeyDone, MatchesQuestion, Query,
    RangeAnswer, Said, SaidValue, ScanAnswer, ScanAsk, ScanQuestion, TextAct, TextAsk, TextMatch,
    TextOptions, TextViewer,
};

pub(crate) const LINE_BYTES: u64 = 20;
pub(crate) const GIB: u64 = 1024 * 1024 * 1024;

pub(crate) enum Content {
    Bytes(Vec<u8>),
    /// So many lines of [`LINE_BYTES`], each with its number.
    Lines(u64),
}

pub(crate) struct TestFile {
    pub content: Content,
    pub version: u32,
    /// How large the parts are in which matches are counted.
    pub part_bytes: u64,
    /// So many lines are written after each look of the core at the file, before it opens it.
    pub grows_by: u64,
    pub asked: Vec<(u64, u64)>,
    pub encodings: Vec<EncodingQuestion>,
}

/// The text of a line of [`Content::Lines`]; the first is 1.
pub(crate) fn numbered(line: u64) -> String {
    format!("line {line:014}\n")
}

pub(crate) fn lines(count: u64) -> String {
    (1..=count).map(numbered).collect()
}

impl TestFile {
    pub(crate) fn of(content: impl Into<Vec<u8>>) -> Self {
        Self::new(Content::Bytes(content.into()))
    }

    pub(crate) fn numbered(lines: u64) -> Self {
        Self::new(Content::Lines(lines))
    }

    fn new(content: Content) -> Self {
        Self {
            content,
            version: 1,
            part_bytes: 10,
            grows_by: 0,
            asked: Vec::new(),
            encodings: Vec::new(),
        }
    }

    pub(crate) fn write(&mut self, content: Content) {
        self.content = content;
        self.version += 1;
    }

    pub(crate) fn size(&self) -> u64 {
        match &self.content {
            Content::Bytes(bytes) => bytes.len() as u64,
            Content::Lines(lines) => lines * LINE_BYTES,
        }
    }

    pub(crate) fn part(&self, from: u64, to: u64) -> Vec<u8> {
        let to = to.min(self.size());
        let from = from.min(to);
        match &self.content {
            Content::Bytes(bytes) => bytes[from as usize..to as usize].to_vec(),
            Content::Lines(_) => {
                let first = from / LINE_BYTES;
                let text: String = (first..to.div_ceil(LINE_BYTES))
                    .map(|line| numbered(line + 1))
                    .collect();
                let start = (from - first * LINE_BYTES) as usize;
                text.as_bytes()[start..start + (to - from) as usize].to_vec()
            }
        }
    }

    pub(crate) fn read(&mut self, from: u64, to: u64) -> RangeAnswer {
        self.asked.push((from, to));
        let bytes = self.part(from, to);
        let seen = self.size();
        if let (Content::Lines(lines), 1..) = (&self.content, self.grows_by) {
            self.write(Content::Lines(lines + self.grows_by));
        }
        RangeAnswer {
            bytes,
            // As the core: bytes to the end that it saw are told to be the end.
            size: if to < seen { self.size() } else { seen },
            version: Some(self.version.to_string()),
        }
    }

    pub(crate) fn asked_bytes(&self) -> u64 {
        self.asked.iter().map(|(from, to)| to - from).sum()
    }

    /// Texts of ASCII only.
    fn matches(&self, query: &Query) -> Vec<TextMatch> {
        let Content::Bytes(bytes) = &self.content else {
            return Vec::new();
        };
        let lower = |text: &[u8]| {
            if query.match_case {
                text.to_vec()
            } else {
                text.to_ascii_lowercase()
            }
        };
        let (text, wanted) = (lower(bytes), lower(query.text.as_bytes()));
        let places = text.windows(wanted.len()).enumerate();
        places
            .filter(|(_, part)| *part == wanted)
            .map(|(at, _)| TextMatch {
                byte: at as u64,
                bytes: wanted.len() as u64,
            })
            .collect()
    }

    fn found(&self, asked: &MatchesQuestion) -> Vec<TextMatch> {
        let within = asked.from.unwrap_or(0)..asked.to.unwrap_or(u64::MAX);
        let mut found = self.matches(&asked.query);
        found.retain(|found| within.contains(&found.byte));
        if asked.back {
            found.reverse();
        }
        found.truncate(asked.limit as usize);
        found
    }

    fn counts(&self, query: &Query) -> Counts {
        let all = self.matches(query);
        let bytes = self.part_bytes;
        let parts = 0..self.size().div_ceil(bytes);
        let of = |part: u64| {
            all.iter()
                .filter(|found| found.byte / bytes == part)
                .count() as u64
        };
        Counts {
            matches: all.len() as u64,
            parts: parts
                .map(|part| CountsPart {
                    byte: part * bytes,
                    bytes,
                    matches: of(part),
                })
                .collect(),
        }
    }

    fn line(&self, line: u64) -> FoundLine {
        match &self.content {
            Content::Lines(lines) => {
                let line = line.min(*lines);
                FoundLine {
                    line,
                    byte: (line - 1) * LINE_BYTES,
                    lines: Some(*lines),
                }
            }
            Content::Bytes(bytes) => {
                let mut starts = vec![0];
                let breaks = bytes.iter().enumerate();
                starts.extend(
                    breaks
                        .filter(|(_, byte)| **byte == b'\n')
                        .map(|(at, _)| at as u64 + 1),
                );
                let line = line.min(starts.len() as u64);
                FoundLine {
                    line,
                    byte: starts[line as usize - 1],
                    lines: Some(starts.len() as u64),
                }
            }
        }
    }

    fn line_at(&self, byte: u64) -> FoundLine {
        let line = match &self.content {
            Content::Lines(_) => byte / LINE_BYTES + 1,
            Content::Bytes(bytes) => {
                let before = bytes[..byte as usize].split(|byte| *byte == b'\n');
                before.count() as u64
            }
        };
        self.line(line)
    }

    pub(crate) fn scan(&self, ask: &ScanAsk) -> ScanAnswer {
        match &ask.question {
            ScanQuestion::LineAt(byte) => ScanAnswer::Line(self.line_at(*byte)),
            ScanQuestion::StartOfLine(line) => ScanAnswer::Line(self.line(*line)),
            ScanQuestion::Matches(asked) => ScanAnswer::Matches(self.found(asked)),
            ScanQuestion::Counts(query) => ScanAnswer::Counts(self.counts(query)),
        }
    }
}

/// A row as it is drawn: a line of the file or a piece of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub from: u64,
    pub to: u64,
    pub text: String,
}

/// A text with someone who reads it.
pub(crate) struct Reader {
    pub text: TextViewer,
    pub file: TestFile,
    pub now: u64,
    /// How many rows are seen.
    pub height: usize,
    /// The first row that is seen, by its first byte.
    pub top: u64,
    /// How often a place was brought into view.
    pub shows: usize,
    /// Reading fails for this reason.
    pub broken: Option<String>,
    /// The next scans fail for these reasons.
    pub scan_failures: Vec<CoreFailure>,
    /// Scans are not answered but kept here.
    pub holds_scans: bool,
    pub held: Vec<(u64, ScanAsk)>,
    pub scans: Vec<ScanQuestion>,
    pub cancelled: Vec<u64>,
}

impl Reader {
    pub(crate) fn of(file: TestFile) -> Self {
        Self::at(file, 0, 40)
    }

    pub(crate) fn at(file: TestFile, place: u64, height: usize) -> Self {
        let options = TextOptions {
            word_wrap: false,
            line_numbers: false,
            break_lines_after: None,
        };
        let mut reader = Self {
            text: TextViewer::new(place, options, 0),
            file,
            now: 0,
            height,
            top: 0,
            shows: 0,
            broken: None,
            scan_failures: Vec::new(),
            holds_scans: false,
            held: Vec::new(),
            scans: Vec::new(),
            cancelled: Vec::new(),
        };
        reader.settle();
        reader
    }

    /// Answers and draws until nothing more is to be done now.
    pub(crate) fn settle(&mut self) {
        for _ in 0..10_000 {
            let asks = self.text.settle(self.now);
            let is_done = asks.is_empty() && self.text.next_wake().is_none_or(|at| at > self.now);
            for ask in asks {
                self.answer(ask);
            }
            self.draw();
            if is_done {
                return;
            }
        }
        panic!("it never settles");
    }

    pub(crate) fn wait(&mut self, milliseconds: u64) {
        let until = self.now + milliseconds;
        while let Some(at) = self.text.next_wake().filter(|at| *at <= until) {
            self.now = at.max(self.now);
            self.settle();
        }
        self.now = until;
        self.settle();
    }

    pub(crate) fn answer(&mut self, ask: TextAsk) {
        match ask {
            TextAsk::Range(ask) => {
                let answer = match &self.broken {
                    Some(why) => Err(why.clone()),
                    None => Ok(self.file.read(ask.from, ask.to)),
                };
                self.text.ranged(ask.id, answer);
            }
            TextAsk::Encoding(ask) => {
                let answer = match &self.broken {
                    Some(why) => Err(why.clone()),
                    None => Ok(self.file.told(ask)),
                };
                self.text.told_encoding(ask.id, answer);
            }
            TextAsk::Token => self.text.token(Ok(("token".to_owned(), 3600))),
            TextAsk::Scan(id, ask) => {
                self.scans.push(ask.question.clone());
                if self.holds_scans {
                    self.held.push((id, ask));
                } else {
                    self.answer_scan(id, &ask);
                }
            }
            TextAsk::CancelScan(id) => self.cancelled.push(id),
            TextAsk::Copy(_) => {}
        }
    }

    fn answer_scan(&mut self, id: u64, ask: &ScanAsk) {
        let answer = if self.scan_failures.is_empty() {
            Ok(self.file.scan(ask))
        } else {
            Err(self.scan_failures.remove(0))
        };
        self.text.scanned(id, answer);
    }

    /// Answers the first of what is held.
    pub(crate) fn release_one(&mut self) {
        let (id, ask) = self.held.remove(0);
        self.answer_scan(id, &ask);
        self.settle();
    }

    /// Answers what was held.
    pub(crate) fn release(&mut self) {
        self.holds_scans = false;
        for (id, ask) in std::mem::take(&mut self.held) {
            self.answer_scan(id, &ask);
        }
        self.settle();
    }

    /// All rows that are loaded.
    pub(crate) fn rows(&self) -> Vec<Row> {
        let blocks = self.text.blocks();
        blocks
            .flat_map(|loaded| {
                let text = self.text.lines_of(loaded.id).unwrap();
                let texts: Vec<_> = text.split_terminator('\u{2}').map(plain).collect();
                assert_eq!(texts.len(), loaded.block.lines.len());
                let lines = loaded.block.lines.iter().zip(texts);
                lines.map(|(line, text)| Row {
                    from: line.from,
                    to: line.to,
                    text,
                })
            })
            .collect()
    }

    /// Where the rows that are loaded begin and end, which is all that scrolling needs.
    fn places(&self) -> Vec<(u64, u64)> {
        let blocks = self.text.blocks();
        let lines = blocks.flat_map(|loaded| loaded.block.lines.iter());
        lines.map(|line| (line.from, line.to)).collect()
    }

    fn draw(&mut self) {
        let show = self.text.take_show();
        let places = self.places();
        let row_of = |byte: u64| places.partition_point(|(_, to)| *to <= byte);
        let last_top = places.len().saturating_sub(self.height);
        let top = row_of(self.top).min(last_top);
        let Some(show) = show else {
            return self.scroll_to(top);
        };
        self.shows += 1;
        let row = row_of(show.target.byte);
        if show.is_seen_enough && (top..top + self.height).contains(&row) {
            return self.scroll_to(top);
        }
        let over = (show.target.fraction * self.height as f64) as usize;
        self.scroll_to(row.saturating_sub(over).min(last_top));
    }

    fn scroll_to(&mut self, top: usize) {
        let places = self.places();
        let Some((from, _)) = places.get(top) else {
            return;
        };
        self.top = *from;
        let last = places[(top + self.height).min(places.len()) - 1];
        self.text.act(TextAct::Seen(self.top, last.1));
    }

    pub(crate) fn scroll(&mut self, rows: isize) {
        let places = self.places();
        let top = places.partition_point(|(_, to)| *to <= self.top);
        let last_top = places.len().saturating_sub(self.height);
        self.scroll_to(top.saturating_add_signed(rows).min(last_top));
        self.settle();
    }

    /// The texts of the rows that are seen.
    pub(crate) fn seen(&self) -> Vec<String> {
        let rows = self.rows().into_iter().skip_while(|row| row.to <= self.top);
        rows.take(self.height).map(|row| row.text).collect()
    }

    /// The bytes that are loaded.
    pub(crate) fn loaded(&self) -> (u64, u64) {
        let from = self
            .text
            .blocks()
            .next()
            .map_or(0, |first| first.block.from);
        (
            from,
            self.text.blocks().last().map_or(0, |last| last.block.to),
        )
    }

    pub(crate) fn loaded_bytes(&self) -> u64 {
        let (from, to) = self.loaded();
        to - from
    }

    pub(crate) fn retry(&mut self) {
        self.text.retry();
        self.settle();
    }

    pub(crate) fn follow(&mut self, is_on: bool) {
        self.text.set_follow(is_on);
        self.settle();
    }

    pub(crate) fn key(&mut self, chord: &str) -> KeyDone {
        let done = self.text.key(chord);
        self.settle();
        done
    }

    /// Does what a plugin asks for.
    pub(crate) fn act(&mut self, act: &ScreenTextAct) {
        self.text.do_act(act);
        self.settle();
    }

    pub(crate) fn go_to_line(&mut self, line: u64) {
        self.act(&ScreenTextAct::GoToLine(ScreenTextActGoToLine { line }));
    }

    pub(crate) fn note(&self) -> String {
        let note = self.text.frame().note;
        note.map_or_else(String::new, |note| written(&note.said))
    }

    pub(crate) fn is_failed(&self) -> bool {
        self.text.frame().note.is_some_and(|note| note.is_failure)
    }

    /// What is told of the search.
    pub(crate) fn outcome(&self) -> String {
        match self.text.news().unwrap().search {
            None => String::new(),
            Some(ScreenTextSearch::Waiting) => "waiting".to_owned(),
            Some(ScreenTextSearch::Searching(_)) => "searching".to_owned(),
            Some(ScreenTextSearch::Stopped) => "stopped".to_owned(),
            Some(ScreenTextSearch::NotFound) => "not found".to_owned(),
            Some(ScreenTextSearch::Failed(failed)) => {
                format!("failed: {}", failed.reason.to_string_lossy())
            }
            Some(ScreenTextSearch::Found(found)) => {
                match (found.number, found.count, found.percent) {
                    (Some(number), Some(count), _) => format!("{number} of {count}"),
                    (_, Some(count), _) => format!("one of {count}"),
                    (.., Some(percent)) => format!("found, counting {percent} %"),
                    _ if found.is_uncounted => "found, not counted".to_owned(),
                    _ => "found".to_owned(),
                }
            }
        }
    }

    /// The number of the line with a byte, as the drawing works it out.
    pub(crate) fn number_at(&self, byte: u64) -> Option<u64> {
        let mut blocks = self.text.blocks();
        let loaded = blocks.find(|loaded| (loaded.block.from..loaded.block.to).contains(&byte))?;
        let lines = loaded.block.lines.iter();
        let begun = lines.filter(|line| line.starts_line && line.from <= byte);
        Some(self.text.lines_before(loaded)? + begun.count() as u64)
    }
}

/// The text of a line without what tells the drawing how it goes on.
fn plain(line: &str) -> String {
    line.replace(['\u{3}', '\n'], "")
}

/// A said text as its key and values.
pub(crate) fn written(said: &Said) -> String {
    let values = said.values.iter().map(|(_, value)| match value {
        SaidValue::Count(value) => value.count.to_string(),
        SaidValue::Size(value) => format!("{} B", value.bytes),
        SaidValue::Text(value) => value.text.to_string_lossy().into_owned(),
    });
    let mut parts = vec![said.key.as_str().to_owned()];
    parts.extend(values);
    parts.join(" ")
}
