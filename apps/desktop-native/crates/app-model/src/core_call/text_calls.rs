//! The questions whose answers come as a stream and how these are read: a part of a file, a picture, and the JSON lines of a
//! scan (ADR-0051) or a folder, which are read as they come.

use fdash_contracts::{
    ApiError, Contract as _, ErrorBody, FormValueDto, Json, ListingItem, PluginSettingsPatchDto,
    PluginSettingsResponseDto, TextLinesItem, TextMatchesItem, Wire as _,
};

use super::image_calls::picture_request;
use super::listing_parts::{self, FolderParts};
use super::{ContentHead, CoreCall, CoreFailure, CoreReply, CoreRequest};
use crate::image::PictureBytes;
use crate::text::{
    Counts, CountsPart, FoundLine, MatchesQuestion, RangeAnswer, ScanAnswer, ScanProgress,
    ScanQuestion, TextMatch, TextOption, TextOptions,
};

const WORD_WRAP: &str = "wordWrap";
const LINE_NUMBERS: &str = "lineNumbers";

/// The request of a range or a scan.
pub(super) fn content_request(call: &CoreCall) -> CoreRequest {
    if let CoreCall::ImagePicture { token } = call {
        return picture_request(token);
    }
    if let CoreCall::List { path, known } = call {
        return listing_parts::request(path, known.as_ref());
    }
    let CoreCall::Scan(ask) = call else {
        let CoreCall::Range { path, from, to } = call else {
            return CoreRequest::Content {
                path: "",
                query: Vec::new(),
                range: None,
            };
        };
        return CoreRequest::Content {
            path: "/fs/content",
            query: vec![("path", path.to_string())],
            range: Some((*from, *to)),
        };
    };
    let mut query = vec![
        ("token", ask.token.clone()),
        ("encoding", ask.encoding.dto().as_str().to_owned()),
    ];
    let path = match &ask.question {
        ScanQuestion::LineAt(byte) => {
            query.push(("byte", byte.to_string()));
            "/fs/text/lines"
        }
        ScanQuestion::StartOfLine(line) => {
            query.push(("line", line.to_string()));
            "/fs/text/lines"
        }
        ScanQuestion::Matches(question) => {
            query.extend(matches_query(question));
            "/fs/text/matches"
        }
    };
    CoreRequest::Content {
        path,
        query,
        range: None,
    }
}

fn matches_query(question: &MatchesQuestion) -> Vec<(&'static str, String)> {
    let mut query = vec![
        ("query", question.query.text.clone()),
        ("limit", question.limit.to_string()),
    ];
    if question.query.match_case {
        query.push(("matchCase", "true".to_owned()));
    }
    if question.back {
        query.push(("direction", "back".to_owned()));
    }
    query.extend(question.from.map(|from| ("from", from.to_string())));
    query.extend(question.to.map(|to| ("to", to.to_string())));
    query
}

pub(super) fn option_patch(option: TextOption, is_on: bool) -> Json {
    let name = match option {
        TextOption::WordWrap => WORD_WRAP,
        TextOption::LineNumbers => LINE_NUMBERS,
    };
    let value = (name, Some(FormValueDto::Bool(is_on)));
    let values = [value].into_iter().collect();
    PluginSettingsPatchDto { values }.to_json()
}

pub(super) fn options_of(answer: PluginSettingsResponseDto) -> CoreReply {
    let is_on = |name: &str, usually: bool| match answer.values.get(name) {
        Some(FormValueDto::Bool(is_on)) => *is_on,
        _ => usually,
    };
    let usual = TextOptions::default();
    CoreReply::TextOptions {
        revision: answer.revision,
        options: TextOptions {
            word_wrap: is_on(WORD_WRAP, usual.word_wrap),
            line_numbers: is_on(LINE_NUMBERS, usual.line_numbers),
        },
    }
}

/// Content while it comes.
#[derive(Debug)]
pub(super) struct Reading {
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
    Picture,
    Folder(FolderParts),
    Lines(Option<FoundLine>),
    Matches {
        matches: Vec<TextMatch>,
        parts: Vec<CountsPart>,
        is_counted: bool,
        /// How many there are, once it is known; without counting 0.
        all: Option<u64>,
    },
    Failed(CoreFailure),
}

impl Reading {
    pub fn of(call: &CoreCall, head: ContentHead) -> Self {
        let kind = match call {
            CoreCall::Range { from, to, .. } if matches!(head.status, 200 | 206 | 416) => {
                let most = usize::try_from(to.saturating_sub(*from)).unwrap_or(usize::MAX);
                Kind::Range(*from, most)
            }
            CoreCall::ImagePicture { .. } if head.status == 200 => Kind::Picture,
            CoreCall::List { .. } if head.status == 200 => {
                FolderParts::new().map_or_else(Kind::Failed, Kind::Folder)
            }
            CoreCall::Scan(ask) if head.status == 200 => match &ask.question {
                ScanQuestion::Matches(question) => Kind::Matches {
                    matches: Vec::new(),
                    parts: Vec::new(),
                    is_counted: question.limit == 0,
                    all: None,
                },
                _ => Kind::Lines(None),
            },
            _ => Kind::Refused,
        };
        Self {
            head,
            bytes: Vec::new(),
            kind,
        }
    }

    pub fn take(&mut self, bytes: &[u8]) -> Option<ScanProgress> {
        self.bytes.extend_from_slice(bytes);
        if matches!(self.kind, Kind::Refused | Kind::Range(..) | Kind::Picture) {
            return None;
        }
        let mut progress = None;
        let end = self.bytes.iter().rposition(|byte| *byte == b'\n')?;
        let rest = self.bytes.split_off(end + 1);
        for line in std::mem::replace(&mut self.bytes, rest).split(|byte| *byte == b'\n') {
            if !line.is_empty() {
                match self.kind.take_line(line) {
                    Ok(told) => progress = told.or(progress),
                    Err(failure) => self.kind = Kind::Failed(failure),
                }
            }
        }
        progress
    }

    pub fn end(self) -> Result<CoreReply, CoreFailure> {
        match self.kind {
            Kind::Refused => Err(refusal(&self.head, &self.bytes)),
            Kind::Picture => Ok(CoreReply::ImagePicture(PictureBytes(self.bytes.into()))),
            Kind::Folder(parts) => parts.end(),
            Kind::Range(from, most) => range(&self.head, self.bytes, from, most),
            Kind::Lines(Some(line)) => Ok(CoreReply::Scan(ScanAnswer::Line(line))),
            Kind::Matches {
                parts,
                is_counted: true,
                all: Some(matches),
                ..
            } => Ok(CoreReply::Scan(ScanAnswer::Counts(Counts {
                matches,
                parts,
            }))),
            Kind::Matches {
                matches,
                all: Some(_),
                ..
            } => Ok(CoreReply::Scan(ScanAnswer::Matches(matches))),
            Kind::Failed(failure) => Err(failure),
            Kind::Lines(None) | Kind::Matches { all: None, .. } => {
                Err(CoreFailure::protocol("The answer has no end."))
            }
        }
    }
}

impl Kind {
    fn take_line(&mut self, line: &[u8]) -> Result<Option<ScanProgress>, CoreFailure> {
        let json = std::str::from_utf8(line).ok();
        let json = json.and_then(|text| Json::parse(text).ok());
        let json = json.ok_or_else(|| CoreFailure::protocol("The answer cannot be read."))?;
        let unknown = |_| CoreFailure::protocol("The answer cannot be read.");
        match self {
            Self::Folder(parts) => parts.take(ListingItem::parse(json).map_err(unknown)?)?,
            Self::Lines(found) => match TextLinesItem::parse(json).map_err(unknown)? {
                TextLinesItem::Waiting => return Ok(Some(ScanProgress::Waiting)),
                TextLinesItem::Progress(told) => return Ok(Some(read_of(told.read, told.of))),
                TextLinesItem::Error(told) => return Err(failure_of(told.error)),
                TextLinesItem::End(_) => {}
                TextLinesItem::Line(line) => {
                    *found = Some(FoundLine {
                        line: line.line,
                        byte: line.byte,
                        lines: line.lines,
                    });
                }
            },
            Self::Matches {
                matches,
                parts,
                all,
                ..
            } => match TextMatchesItem::parse(json).map_err(unknown)? {
                TextMatchesItem::Waiting => return Ok(Some(ScanProgress::Waiting)),
                TextMatchesItem::Progress(told) => return Ok(Some(read_of(told.read, told.of))),
                TextMatchesItem::Error(told) => return Err(failure_of(told.error)),
                TextMatchesItem::End(end) => *all = Some(end.matches.unwrap_or_default()),
                TextMatchesItem::Match(found) => matches.push(TextMatch {
                    byte: found.byte,
                    bytes: found.bytes,
                }),
                TextMatchesItem::Part(part) => parts.push(CountsPart {
                    byte: part.byte,
                    bytes: part.bytes,
                    matches: part.matches,
                }),
            },
            Self::Refused | Self::Range(..) | Self::Picture | Self::Failed(_) => {}
        }
        Ok(None)
    }
}

const fn read_of(read: u64, of: u64) -> ScanProgress {
    ScanProgress::Read { read, of }
}

fn failure_of(error: ErrorBody) -> CoreFailure {
    CoreFailure::of(&ApiError { error })
}

/// A refusal is the JSON of an API error.
fn refusal(head: &ContentHead, bytes: &[u8]) -> CoreFailure {
    let json = std::str::from_utf8(bytes).ok();
    let json = json.and_then(|text| Json::parse(text).ok());
    match json.and_then(|json| ApiError::parse(json).ok()) {
        Some(error) => CoreFailure::of(&error),
        None => CoreFailure::protocol(format!("HTTP {}", head.status)),
    }
}

fn range(
    head: &ContentHead,
    mut bytes: Vec<u8>,
    from: u64,
    most: usize,
) -> Result<CoreReply, CoreFailure> {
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
    Ok(CoreReply::Range(RangeAnswer {
        bytes,
        size,
        version: head.header("last-modified").map(str::to_owned),
    }))
}
