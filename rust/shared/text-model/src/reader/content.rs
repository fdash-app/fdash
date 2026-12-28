//! How the questions about a file travel to the core. Whoever carries them sends the request and hands on the head and the
//! bytes of the answer.

use fdash_contracts::{ApiError, ErrorBody, Json, Wire as _, WireText};

use super::letters::EncodingQuestion;
use super::scans::{Query, ScanAsk, ScanQuestion};

/// Why the core did not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoreFailure {
    /// The code of the contract, such as `NOT_FOUND`; empty when no answer came.
    pub code: String,
    pub message: String,
    /// `details.reason` of the contract, where a code has several.
    pub reason: String,
}

impl CoreFailure {
    pub fn of(error: &ApiError) -> Self {
        Self::of_body(&error.error)
    }

    pub fn of_body(error: &ErrorBody) -> Self {
        let text = |text: &WireText| text.to_string_lossy().into_owned();
        let details = error.details.as_ref();
        let reason = details.and_then(|details| details.get("reason")?.as_text());
        Self {
            code: error.code.as_str().to_owned(),
            message: text(&error.message),
            reason: reason.map_or_default(text),
        }
    }

    /// The file was changed while it was read.
    pub(crate) fn is_changed(&self) -> bool {
        self.reason == "sourceChanged"
    }

    pub fn protocol(message: impl Into<String>) -> Self {
        Self {
            code: "PROTOCOL_ERROR".to_owned(),
            message: message.into(),
            reason: String::new(),
        }
    }
}

/// What cannot be read of an answer.
impl From<String> for CoreFailure {
    fn from(message: String) -> Self {
        Self::protocol(message)
    }
}

/// Content that comes as a stream, by its place below the API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentRequest {
    pub path: &'static str,
    pub query: Vec<(&'static str, String)>,
    /// Up to but not including the second byte.
    pub range: Option<(u64, u64)>,
}

impl ContentRequest {
    /// A part of a file.
    pub fn range(file: String, from: u64, to: u64) -> Self {
        Self {
            path: "/fs/content",
            query: vec![("path", file)],
            range: Some((from, to)),
        }
    }

    pub fn encoding(file: String, question: EncodingQuestion) -> Self {
        let asked = match question {
            EncodingQuestion::Found(byte) => ("byte", byte.to_string()),
            EncodingQuestion::Letters(encoding) => ("encoding", encoding.as_str().to_owned()),
        };
        Self {
            path: "/fs/encoding",
            query: vec![("path", file), asked],
            range: None,
        }
    }

    pub fn scan(ask: &ScanAsk) -> Self {
        let mut query = vec![
            ("token", ask.token.clone()),
            ("encoding", ask.encoding.as_str().to_owned()),
        ];
        let path = match &ask.question {
            ScanQuestion::LineAt(byte) => {
                query.push(("byte", byte.to_string()));
                "/public/files/text/lines"
            }
            ScanQuestion::StartOfLine(line) => {
                query.push(("line", line.to_string()));
                "/public/files/text/lines"
            }
            ScanQuestion::Matches(question) => {
                query.extend(query_of(&question.query));
                query.push(("limit", question.limit.to_string()));
                if question.back {
                    query.push(("direction", "back".to_owned()));
                }
                query.extend(question.from.map(|from| ("from", from.to_string())));
                query.extend(question.to.map(|to| ("to", to.to_string())));
                "/public/files/text/matches"
            }
            ScanQuestion::Counts(wanted) => {
                query.extend(query_of(wanted));
                // The core counts instead of naming them.
                query.push(("limit", "0".to_owned()));
                "/public/files/text/matches"
            }
        };
        Self {
            path,
            query,
            range: None,
        }
    }

    /// The header `Range`.
    pub fn range_header(&self) -> Option<String> {
        self.range
            .map(|(from, to)| format!("bytes={from}-{}", to.saturating_sub(1)))
    }
}

fn query_of(query: &Query) -> Vec<(&'static str, String)> {
    let mut asked = vec![("query", query.text.clone())];
    if query.match_case {
        asked.push(("matchCase", "true".to_owned()));
    }
    asked
}

/// The beginning of the answer to a [`ContentRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContentHead {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

impl ContentHead {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(known, _)| known.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }

    /// Why there is no content: the body of a refusal is the JSON of an API error.
    pub fn refusal(&self, bytes: &[u8]) -> CoreFailure {
        match json_of(bytes).and_then(|json| ApiError::read(json).ok()) {
            Some(error) => CoreFailure::of(&error),
            None => CoreFailure::protocol(format!("HTTP {}", self.status)),
        }
    }
}

pub fn json_of(bytes: &[u8]) -> Option<Json> {
    Json::parse(std::str::from_utf8(bytes).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use fdash_contracts::RouteName;

    use super::super::charset::TextEncoding;
    use super::super::letters::EncodingQuestion;
    use super::{ContentRequest, Query, ScanAsk, ScanQuestion};

    #[test]
    fn scans_ask_the_routes_of_the_contracts() {
        let path = |question| {
            let (token, encoding) = ("t".to_owned(), TextEncoding::Utf8);
            let ask = ScanAsk {
                token,
                encoding,
                question,
            };
            Some(ContentRequest::scan(&ask).path)
        };
        let route = |name: RouteName| name.route().map(|route| route.path);
        assert_eq!(path(ScanQuestion::LineAt(0)), route(RouteName::TextLines));
        assert_eq!(
            path(ScanQuestion::StartOfLine(1)),
            route(RouteName::TextLines)
        );
        let query = Query {
            text: "a".to_owned(),
            match_case: false,
        };
        assert_eq!(
            path(ScanQuestion::Counts(query)),
            route(RouteName::TextMatches)
        );
        let asked = ContentRequest::encoding("f".to_owned(), EncodingQuestion::Found(0));
        assert_eq!(Some(asked.path), route(RouteName::FileEncoding));
    }
}
