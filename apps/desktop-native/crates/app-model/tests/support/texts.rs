//! Files of text for the core in memory: their bytes, and what the scans of the core say of them. A file may be larger
//! than the memory, because its bytes are made when they are asked for.

#![expect(
    clippy::indexing_slicing,
    reason = "tests end where their own setup is wrong"
)]

use std::collections::BTreeMap;

use super::images::Images;
use fdash_app_model::ContentHead;
use fdash_contracts::{Contract as _, FormValueDto, Json, PluginSettingsPatchDto};

/// Every line of an endless file takes as many bytes.
const LINE: u64 = 64;
/// Counts are told for parts of this size.
const PART: usize = 4096;

#[derive(Debug, Clone)]
pub enum TestFile {
    Bytes(Vec<u8>),
    /// So many lines `line 00000000001 ...`.
    Lines(u64),
}

impl TestFile {
    pub fn size(&self) -> u64 {
        match self {
            Self::Bytes(bytes) => bytes.len() as u64,
            Self::Lines(count) => count * LINE,
        }
    }

    fn read(&self, from: u64, to: u64) -> Vec<u8> {
        let to = to.min(self.size());
        match self {
            Self::Bytes(bytes) => bytes[index(from.min(to))..index(to)].to_vec(),
            Self::Lines(_) => {
                let first = from / LINE;
                let text: String = (first..=to / LINE).map(numbered_line).collect();
                let begin = index(from - first * LINE);
                text.as_bytes()[begin..begin + index(to.saturating_sub(from))].to_vec()
            }
        }
    }
}

/// The line of a number, the first is 0.
pub fn numbered_line(number: u64) -> String {
    let text = format!("line {:011} of a large file", number + 1);
    format!("{text:.<63}\n")
}

fn index(byte: u64) -> usize {
    usize::try_from(byte).unwrap()
}

#[derive(Debug, Clone)]
pub struct Contents {
    /// By their path; a file of a listing that is not here has three lines.
    pub files: BTreeMap<String, TestFile>,
    /// A change of a file raises it.
    pub version: u64,
    /// The token of the scans that holds now.
    pub token: u64,
    pub options: (bool, bool),
    pub revision: u64,
    pub is_saving_refused: bool,
    /// The ranges that were read, and the scans.
    pub reads: Vec<(u64, u64)>,
    pub scans: Vec<String>,
    pub images: Images,
}

impl Default for Contents {
    fn default() -> Self {
        Self {
            files: BTreeMap::new(),
            version: 1,
            token: 1,
            options: (true, false),
            revision: 1,
            is_saving_refused: false,
            reads: Vec::new(),
            scans: Vec::new(),
            images: Images::default(),
        }
    }
}

type Pairs<'a> = &'a [(&'static str, String)];

fn value<'a>(query: Pairs<'a>, name: &str) -> Option<&'a str> {
    let mut query = query.iter();
    let found = query.find(|(known, _)| *known == name);
    found.map(|(_, value)| value.as_str())
}

fn number(query: Pairs<'_>, name: &str) -> Option<u64> {
    value(query, name).map(|number| number.parse().unwrap())
}

impl Contents {
    pub fn put(&mut self, path: &str, bytes: impl Into<Vec<u8>>) {
        self.files
            .insert(path.to_owned(), TestFile::Bytes(bytes.into()));
        self.version += 1;
    }

    fn file(&self, path: &str) -> TestFile {
        let usual = || TestFile::Bytes(b"first\nsecond\nthird".to_vec());
        self.files.get(path).cloned().unwrap_or_else(usual)
    }

    pub fn token(&self, path: &str) -> String {
        let name = format!("{}!{path}", self.token);
        let token: String = name.bytes().map(|byte| format!("{byte:02x}")).collect();
        format!(r#"{{"token":"{token}.a","expiresInSeconds":600}}"#)
    }

    /// The settings of the plugin, after a change when there is one.
    pub fn options(&mut self, patch: Option<&Json>) -> String {
        if let Some(patch) = patch {
            let patch = PluginSettingsPatchDto::parse(patch.clone()).unwrap();
            for (name, value) in patch.values.iter() {
                let is_on = matches!(value, Some(FormValueDto::Bool(true)));
                match name.to_string_lossy().as_ref() {
                    "wordWrap" => self.options.0 = is_on,
                    _ => self.options.1 = is_on,
                }
            }
            self.revision += 1;
        }
        let (wrap, numbers) = self.options;
        format!(
            r#"{{"revision":{},"schema":{{"type":"object","properties":{{}}}},"values":{{"wordWrap":{wrap},"lineNumbers":{numbers}}},"sets":{{"phone":{{}}}},"secrets":{{}}}}"#,
            self.revision
        )
    }

    pub fn answer(
        &mut self,
        route: &str,
        query: Pairs<'_>,
        range: Option<(u64, u64)>,
    ) -> (ContentHead, Vec<u8>) {
        if route == "/fs/content" {
            return self.range(value(query, "path").unwrap(), range.unwrap());
        }
        if route == "/fs/rendition" {
            return self.images.read(value(query, "token").unwrap());
        }
        let shown: Vec<_> = query
            .iter()
            .filter(|(name, _)| !matches!(*name, "token" | "encoding"))
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        self.scans.push(shown.join("&"));
        let token = value(query, "token").unwrap().trim_end_matches(".a");
        let pairs = token.as_bytes().chunks(2);
        let name = pairs.map(|pair| {
            let pair = std::str::from_utf8(pair).unwrap();
            u8::from_str_radix(pair, 16).unwrap()
        });
        let name = String::from_utf8(name.collect()).unwrap();
        let (version, path) = name.split_once('!').unwrap();
        if version != self.token.to_string() {
            let error = r#"{"error":{"code":"PERMISSION_DENIED","message":"old"}}"#;
            return (head(403), error.as_bytes().to_vec());
        }
        let file = self.file(path);
        let lines = if route == "/fs/text/lines" {
            line_answer(&file, query)
        } else {
            matches_answer(&file, query)
        };
        let end = lines.join("\n") + "\n";
        (head(200), end.into_bytes())
    }

    fn range(&mut self, path: &str, (from, to): (u64, u64)) -> (ContentHead, Vec<u8>) {
        self.reads.push((from, to));
        let file = self.file(path);
        let size = file.size();
        let mut head = head(if from < size { 206 } else { 416 });
        let bytes = if from < size {
            file.read(from, to)
        } else {
            Vec::new()
        };
        let place = if from < size {
            format!("{from}-{}", from + bytes.len() as u64 - 1)
        } else {
            "*".to_owned()
        };
        head.headers = vec![
            ("Content-Range".to_owned(), format!("bytes {place}/{size}")),
            ("Last-Modified".to_owned(), format!("v{}", self.version)),
        ];
        (head, bytes)
    }
}

const fn head(status: u16) -> ContentHead {
    ContentHead {
        status,
        headers: Vec::new(),
    }
}

fn line_answer(file: &TestFile, query: Pairs<'_>) -> Vec<String> {
    let (line, byte, lines) = match file {
        TestFile::Lines(count) => {
            let line = match number(query, "byte") {
                Some(byte) => byte / LINE,
                None => number(query, "line").unwrap() - 1,
            };
            let line = line.min(*count);
            (line + 1, line * LINE, None)
        }
        TestFile::Bytes(bytes) => {
            let breaks = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
            let starts: Vec<_> = std::iter::once(0)
                .chain(breaks.map(|(at, _)| at as u64 + 1))
                .collect();
            let line = match number(query, "byte") {
                Some(byte) => starts.partition_point(|start| *start <= byte),
                None => index(number(query, "line").unwrap()).min(starts.len()),
            };
            let count = starts.len() as u64;
            (line as u64, starts[line - 1], Some(count))
        }
    };
    let lines = lines.map_or(String::new(), |lines| format!(r#","lines":{lines}"#));
    vec![
        r#"{"type":"waiting"}"#.to_owned(),
        format!(r#"{{"type":"progress","read":10,"of":{}}}"#, file.size()),
        format!(r#"{{"type":"line","line":{line},"byte":{byte}{lines}}}"#),
        format!(r#"{{"type":"end","size":{}}}"#, file.size()),
    ]
}

/// Looks through at most a few MB of a large file: the tests put what they look for near.
fn matches_answer(file: &TestFile, query: Pairs<'_>) -> Vec<String> {
    let needle = value(query, "query").unwrap();
    let is_exact = value(query, "matchCase").is_some();
    let is_back = value(query, "direction").is_some();
    let limit = index(number(query, "limit").unwrap());
    let from = number(query, "from").unwrap_or(0);
    let to = number(query, "to").unwrap_or(u64::MAX).min(file.size());
    let most = 4 * 1024 * 1024;
    let (from, to) = if is_back {
        (from.max(to.saturating_sub(most)), to)
    } else {
        (from, to.min(from + most))
    };
    let mut bytes = file.read(from, to + needle.len() as u64 - 1);
    let mut needle = needle.as_bytes().to_vec();
    if !is_exact {
        bytes.make_ascii_lowercase();
        needle.make_ascii_lowercase();
    }
    let mut found = Vec::new();
    let mut at = 0;
    while at + needle.len() <= bytes.len() {
        if bytes[at..].starts_with(&needle) {
            found.push(from + at as u64);
            at += needle.len();
        } else {
            at += 1;
        }
    }
    let count = found.len();
    let mut lines: Vec<String> = Vec::new();
    if limit == 0 {
        for part in 0..=index(to - from) / PART {
            let byte = from + (part * PART) as u64;
            let end = (byte + PART as u64).min(to);
            let matches = found.iter().filter(|at| (byte..end).contains(at)).count();
            // The core leaves out parts with none.
            if matches == 0 {
                continue;
            }
            lines.push(format!(
                r#"{{"type":"part","byte":{byte},"bytes":{},"matches":{matches}}}"#,
                end - byte
            ));
        }
    }
    if is_back {
        found.reverse();
    }
    for byte in found.iter().take(limit) {
        let bytes = needle.len();
        lines.push(format!(
            r#"{{"type":"match","byte":{byte},"bytes":{bytes}}}"#
        ));
    }
    let size = file.size();
    lines.push(format!(
        r#"{{"type":"end","size":{size},"matches":{count}}}"#
    ));
    lines
}
