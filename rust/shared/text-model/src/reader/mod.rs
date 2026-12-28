//! Reads a text: its bytes in parts, how they are decoded, where its lines begin, and the questions to the core about all
//! of it. It knows nothing of who looks at the text; several views may look at one.

mod block;
mod bytes;
mod charset;
mod content;
mod file;
mod letters;
mod lines;
mod parts;
mod piece_length;
mod questions;
mod ranges;
mod reading;
mod scans;

pub use block::Block;
pub use bytes::FileBytes;
pub use charset::{Charset, TextEncoding, is_part_utf8, mark_of, steps};
pub use content::{ContentHead, ContentRequest, CoreFailure, json_of};
pub use file::TextFile;
pub use letters::{EncodingAsk, EncodingQuestion};
pub use lines::{Edge, Piece, break_length, shown, text_of};
pub use ranges::{Missing, News, RangeAnswer, RangeAsk, WhyNotRead};
pub use reading::{ContentAnswer, Reading, whole_lines};
pub use scans::{
    Counts, CountsPart, FoundLine, MatchesQuestion, Query, ScanAnswer, ScanAsk, ScanProgress,
    ScanQuestion, TextMatch,
};

pub(crate) use bytes::index;
pub(crate) use charset::has_broken;
pub(crate) use file::{BLOCK_LINES, FIRST_LINES};
pub(crate) use scans::Scans;

/// What the app shall ask the core for a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderAsk {
    Range(RangeAsk),
    /// The token for the scans.
    Token,
    Scan(u64, ScanAsk),
    CancelScan(u64),
    Encoding(EncodingAsk),
}

/// The answer to a scan that is still waited for.
pub type Scanned = Result<ScanAnswer, String>;

#[derive(Debug, Default)]
pub(crate) struct TextReader {
    pub(crate) file: TextFile,
    pub(crate) scans: Scans,
}

impl TextReader {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Reads a text from memory.
    pub(crate) fn own() -> Self {
        Self {
            file: TextFile::own(),
            ..Self::default()
        }
    }

    pub(crate) fn encoding(&self) -> TextEncoding {
        self.file.charset.encoding()
    }

    pub(crate) fn is_binary(&self) -> bool {
        self.file.is_binary
    }

    /// Where the text begins, behind a byte order mark.
    pub(crate) fn start(&self) -> u64 {
        self.file.start
    }

    /// The size of the file as far as it is known.
    pub(crate) fn end(&self) -> u64 {
        self.file.end()
    }

    /// Whether it is small enough to be loaded whole.
    pub(crate) fn is_small(&self) -> bool {
        self.file.is_small()
    }

    /// Asks how large the file is now; the answer is [`News::Refreshed`].
    pub(crate) fn refresh(&mut self) {
        self.file.bytes.refresh();
    }

    /// Nobody sees the text: what can be read again is let go.
    pub(crate) fn rest(&mut self) {
        self.file.bytes.rest();
    }

    /// What was wished since the last call.
    pub(crate) fn asks(&mut self, now: u64) -> Vec<ReaderAsk> {
        let ranges = self.file.bytes.asks().into_iter().map(ReaderAsk::Range);
        let encoding = self.file.asks_encoding().map(ReaderAsk::Encoding);
        let (read_in, is_known) = (self.encoding(), self.file.is_told());
        ranges
            .chain(encoding)
            .chain(self.scans.asks(now, read_in, is_known))
            .collect()
    }

    /// Takes how the file is read, or why the core did not say it.
    #[must_use = "every view of the text has to be told"]
    pub(crate) fn told_encoding(&mut self, id: u64, answer: Result<Charset, String>) -> News {
        let (charset, why) = match answer {
            Ok(charset) => (Some(charset), None),
            Err(why) => (None, Some(why)),
        };
        let is_waited = self.file.told_encoding(id, charset);
        let failed = why.filter(|_| is_waited);
        failed.map_or(News::Nothing, |why| News::NotRead(WhyNotRead::Failed(why)))
    }

    /// Takes bytes, or why they did not come. What that tells of the file has to be told to every view of it.
    #[must_use = "every view of the text has to be told"]
    pub(crate) fn ranged(&mut self, id: u64, answer: Result<RangeAnswer, String>) -> News {
        match answer {
            Ok(answer) => self.file.take(id, answer),
            Err(why) if self.file.bytes.failed(id) => News::NotRead(WhyNotRead::Failed(why)),
            Err(_) => News::Nothing,
        }
    }

    /// The token of the scans with its life in seconds.
    pub(crate) fn token(&mut self, token: String, seconds: u64, now: u64) {
        self.scans.token(token, seconds, now);
    }

    /// There is no token: the scans that have failed with it, for the views.
    pub(crate) fn no_token(&mut self) -> Vec<u64> {
        self.scans.no_token()
    }

    /// Takes the answer to a scan, for the views; nothing when nobody waits for it, or when it failed and is asked once
    /// more.
    #[must_use = "the views wait for it"]
    pub(crate) fn scanned(
        &mut self,
        scan: u64,
        answer: Result<ScanAnswer, CoreFailure>,
    ) -> Option<Scanned> {
        match answer {
            Ok(answer) => self.scans.answered(scan).then_some(Ok(answer)),
            Err(why) => self.scans.failed(scan, &why).then_some(Err(why.message)),
        }
    }
}
