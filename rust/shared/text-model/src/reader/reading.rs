//! How the answers of the core are read as they come: a part of a file, and the JSON lines of a scan (ADR-0051).

use fdash_contracts::{FileEncoding, TextLinesItem, TextMatchesItem, Wire};

use super::charset::Charset;
use super::content::{ContentHead, CoreFailure, json_of};
use super::ranges::RangeAnswer;
use super::scans::{
    Counts, CountsPart, FoundLine, ScanAnswer, ScanProgress, ScanQuestion, TextMatch,
};

/// What came of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentAnswer {
    Range(RangeAnswer),
    Scan(ScanAnswer),
    Encoding(Charset),
}

/// An answer while it comes.
#[derive(Debug)]
pub struct Reading {
    head: ContentHead,
    /// The whole answer, or the line of a scan that has not ended.
    bytes: Vec<u8>,
    kind: Kind,
}

#[derive(Debug)]
enum Kind {
    Refused,
    /// From this byte on, at most so many.
    Range(u64, usize),
    Encoding,
    Lines(Option<FoundLine>),
    /// With whether all of them are there.
    Matches(Vec<TextMatch>, bool),
    /// With how many there are, once it is known.
    Counts(Vec<CountsPart>, Option<u64>),
    Failed(CoreFailure),
}

impl Reading {
    /// Of the bytes from `from` up to but not including `to`.
    pub fn range(from: u64, to: u64, head: ContentHead) -> Self {
        let most = usize::try_from(to.saturating_sub(from)).unwrap_or(usize::MAX);
        let is_read = matches!(head.status, 200 | 206 | 416);
        Self::new(head, is_read, Kind::Range(from, most))
    }

    pub fn scan(question: &ScanQuestion, head: ContentHead) -> Self {
        let is_read = head.status == 200;
        let kind = match question {
            ScanQuestion::Matches(_) => Kind::Matches(Vec::new(), false),
            ScanQuestion::Counts(_) => Kind::Counts(Vec::new(), None),
            _ => Kind::Lines(None),
        };
        Self::new(head, is_read, kind)
    }

    pub fn encoding(head: ContentHead) -> Self {
        let is_read = head.status == 200;
        Self::new(head, is_read, Kind::Encoding)
    }

    fn new(head: ContentHead, is_read: bool, kind: Kind) -> Self {
        Self {
            head,
            bytes: Vec::new(),
            kind: if is_read { kind } else { Kind::Refused },
        }
    }

    /// Takes the next bytes, and says how far a scan is when they tell it.
    pub fn take(&mut self, bytes: &[u8]) -> Option<ScanProgress> {
        self.bytes.extend_from_slice(bytes);
        if matches!(self.kind, Kind::Refused | Kind::Range(..) | Kind::Encoding) {
            return None;
        }
        let mut progress = None;
        for line in whole_lines(&mut self.bytes) {
            match self.kind.take_line(&line) {
                Ok(told) => progress = told.or(progress),
                Err(failure) => self.kind = Kind::Failed(failure),
            }
        }
        progress
    }

    pub fn end(self) -> Result<ContentAnswer, CoreFailure> {
        match self.kind {
            Kind::Refused => Err(self.head.refusal(&self.bytes)),
            Kind::Range(from, most) => Ok(ContentAnswer::Range(range(
                &self.head, self.bytes, from, most,
            ))),
            Kind::Encoding => charset(&self.bytes).map(ContentAnswer::Encoding),
            Kind::Lines(Some(line)) => Ok(ContentAnswer::Scan(ScanAnswer::Line(line))),
            Kind::Matches(matches, true) => Ok(ContentAnswer::Scan(ScanAnswer::Matches(matches))),
            Kind::Counts(parts, Some(matches)) => {
                Ok(ContentAnswer::Scan(ScanAnswer::Counts(Counts {
                    matches,
                    parts,
                })))
            }
            Kind::Failed(failure) => Err(failure),
            Kind::Lines(None) | Kind::Matches(_, false) | Kind::Counts(_, None) => {
                Err(CoreFailure::protocol("The answer has no end."))
            }
        }
    }
}

impl Kind {
    fn take_line(&mut self, line: &[u8]) -> Result<Option<ScanProgress>, CoreFailure> {
        match self {
            Self::Lines(found) => match item(line)? {
                TextLinesItem::Waiting => return Ok(Some(ScanProgress::Waiting)),
                TextLinesItem::Progress(told) => return Ok(Some(read_of(told.read, told.of))),
                TextLinesItem::Error(told) => return Err(CoreFailure::of_body(&told.error)),
                TextLinesItem::End(_) => {}
                TextLinesItem::Line(line) => {
                    *found = Some(FoundLine {
                        line: line.line,
                        byte: line.byte,
                        lines: line.lines,
                    });
                }
            },
            Self::Matches(matches, is_whole) => match item(line)? {
                TextMatchesItem::Match(found) => matches.push(TextMatch {
                    byte: found.byte,
                    bytes: found.bytes,
                }),
                TextMatchesItem::End(_) => *is_whole = true,
                other => return told_of(other),
            },
            Self::Counts(parts, all) => match item(line)? {
                TextMatchesItem::Part(part) => parts.push(CountsPart {
                    byte: part.byte,
                    bytes: part.bytes,
                    matches: part.matches,
                }),
                TextMatchesItem::End(end) => *all = Some(end.matches.unwrap_or_default()),
                other => return told_of(other),
            },
            Self::Refused | Self::Range(..) | Self::Encoding | Self::Failed(_) => {}
        }
        Ok(None)
    }
}

fn told_of(item: TextMatchesItem) -> Result<Option<ScanProgress>, CoreFailure> {
    match item {
        TextMatchesItem::Waiting => Ok(Some(ScanProgress::Waiting)),
        TextMatchesItem::Progress(told) => Ok(Some(read_of(told.read, told.of))),
        TextMatchesItem::Error(told) => Err(CoreFailure::of_body(&told.error)),
        _ => Ok(None),
    }
}

/// Takes the lines of JSON that are whole from what came, and leaves the one that has not ended.
pub fn whole_lines(bytes: &mut Vec<u8>) -> Vec<Vec<u8>> {
    let Some(end) = bytes.iter().rposition(|byte| *byte == b'\n') else {
        return Vec::new();
    };
    let rest = bytes.split_off(end + 1);
    let whole = std::mem::replace(bytes, rest);
    let lines = whole.split(|byte| *byte == b'\n');
    let lines = lines.filter(|line| !line.is_empty());
    lines.map(<[u8]>::to_vec).collect()
}

/// A line of a scan's answer, or a whole answer.
fn item<T: Wire>(line: &[u8]) -> Result<T, CoreFailure> {
    json_of(line)
        .and_then(|json| T::read(json).ok())
        .ok_or_else(|| CoreFailure::protocol("The answer cannot be read."))
}

fn charset(answer: &[u8]) -> Result<Charset, CoreFailure> {
    let answer: FileEncoding = item(answer)?;
    let charset = match &answer.upper {
        Some(upper) => Charset::one_byte(answer.encoding, &upper.to_string_lossy()),
        None => Charset::of(answer.encoding),
    };
    charset.ok_or_else(|| CoreFailure::protocol("The answer cannot be read."))
}

const fn read_of(read: u64, of: u64) -> ScanProgress {
    ScanProgress::Read { read, of }
}

fn range(head: &ContentHead, mut bytes: Vec<u8>, from: u64, most: usize) -> RangeAnswer {
    let total = head.header("content-range").and_then(|range| {
        let (_, total) = range.rsplit_once('/')?;
        total.parse().ok()
    });
    let size = match head.status {
        416 => {
            bytes.clear();
            total.unwrap_or_default()
        }
        206 => total.unwrap_or(from + bytes.len() as u64),
        // A core without ranges sends the whole file at once.
        _ => {
            let size = bytes.len() as u64;
            let start = usize::try_from(from).unwrap_or(usize::MAX);
            bytes.drain(..start.min(bytes.len()));
            size
        }
    };
    bytes.truncate(most);
    RangeAnswer {
        bytes,
        size,
        version: head.header("last-modified").map(str::to_owned),
    }
}
