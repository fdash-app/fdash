//! Sees the first line of every request before it is parsed.
//!
//! `http::Uri` cuts a target at `#` and says nothing. A proxy that asks somebody else whether a request may
//! pass has then asked about another address than the one served, so a request with a `#` in its first line
//! has to be known. Where a request begins is not guessed. The parser is given bytes only up to the next empty
//! line, so when it answers with a request, the last thing it was given is the end of that request's headers.
//! They hold no empty line themselves, so they began after the empty line before, or after a body whose length
//! the parser said. A body in chunks ends with an empty line too, before which its last chunk has a line that
//! begins with a 0. The parser is stopped only at an empty line that may be that end, and at the next one.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Where the bytes of a connection stand. What reads them and what serves its requests share it.
#[derive(Debug, Clone, Default)]
pub(super) struct RequestHeads(Arc<Mutex<Part>>);

/// What the next byte belongs to.
#[derive(Debug)]
enum Part {
    Head(Lines),
    /// The rest of a body, so many bytes.
    Body(u64),
    Chunks(Chunks),
    /// Another protocol.
    Upgraded,
}

impl Default for Part {
    fn default() -> Self {
        Self::Head(Lines::default())
    }
}

/// A body in chunks or, after what may be its end, perhaps the next request.
#[derive(Debug, Default)]
struct Chunks {
    lines: Lines,
    /// The lines before these may have been the end of the body.
    follows_end: bool,
}

/// The lines up to an empty one, as far as they came.
#[derive(Debug, Default)]
struct Lines {
    line: Line,
    column: Column,
    has_fragment: bool,
    /// One begins with a 0, as that of the last chunk does.
    has_zero: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// Empty lines may precede a request.
    #[default]
    Before,
    First,
    Later,
    /// The empty line came.
    Ended,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Column {
    #[default]
    Start,
    /// After a carriage return at the start of a line.
    Return,
    Within,
}

impl RequestHeads {
    fn part(&self) -> MutexGuard<'_, Part> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many of the `bytes` that came next the parser may have now: at least one of some, or `None` when
    /// it wants more although it has a whole request, which it never should.
    pub(super) fn pass(&self, bytes: &[u8]) -> Option<usize> {
        let mut part = self.part();
        match &mut *part {
            Part::Head(lines) if lines.line == Line::Ended => None,
            Part::Head(lines) => Some(lines.pass(bytes)),
            Part::Chunks(chunks) => Some(chunks.pass(bytes)),
            Part::Body(left) => {
                let passed =
                    usize::try_from(*left).map_or(bytes.len(), |left| left.min(bytes.len()));
                *left -= passed as u64;
                if *left == 0 {
                    *part = Part::default();
                }
                Some(passed)
            }
            Part::Upgraded => Some(bytes.len()),
        }
    }

    /// The parser answered with a request whose body has `length` bytes; without a length it comes in
    /// chunks. Says whether the first line had a `#`, so that the target is not the one the parser shows.
    pub(super) fn begin(&self, length: Option<u64>) -> bool {
        let mut part = self.part();
        let head = match &*part {
            Part::Head(lines) => Some(lines),
            Part::Chunks(chunks) => chunks.follows_end.then_some(&chunks.lines),
            Part::Body(_) | Part::Upgraded => None,
        };
        let head = head.filter(|lines| lines.line == Line::Ended);
        // A request whose first line was not seen is none to serve.
        let has_fragment = head.is_none_or(|lines| lines.has_fragment);
        *part = match length {
            Some(0) => Part::default(),
            Some(length) => Part::Body(length),
            None => Part::Chunks(Chunks::default()),
        };
        has_fragment
    }

    /// The connection speaks another protocol from now on.
    pub(super) fn upgrade(&self) {
        *self.part() = Part::Upgraded;
    }
}

impl Chunks {
    /// Takes `bytes` up to the next empty line that may end the body or a request, and says how many.
    fn pass(&mut self, bytes: &[u8]) -> usize {
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.lines.line == Line::Ended {
                self.follows_end = self.lines.has_zero;
                self.lines = Lines::default();
            }
            let (_, after) = rest.split_at(self.lines.pass(rest));
            rest = after;
            if self.lines.line == Line::Ended && (self.follows_end || self.lines.has_zero) {
                break;
            }
        }
        bytes.len() - rest.len()
    }
}

impl Lines {
    /// Takes `bytes` up to the empty line and says how many. Lines end as they do for `httparse`: with a line
    /// feed, before which a carriage return may stand.
    fn pass(&mut self, bytes: &[u8]) -> usize {
        let mut rest = bytes;
        while let Some((byte, after)) = rest.split_first() {
            if self.column != Column::Within && *byte == b'\n' {
                self.column = Column::Start;
                rest = after;
                if self.line != Line::Before {
                    self.line = Line::Ended;
                    break;
                }
            } else if self.column == Column::Start && *byte == b'\r' {
                self.column = Column::Return;
                rest = after;
            } else {
                rest = self.pass_text(rest);
            }
        }
        bytes.len() - rest.len()
    }

    /// Takes the rest of a line that is not empty and answers what follows.
    fn pass_text<'a>(&mut self, bytes: &'a [u8]) -> &'a [u8] {
        if self.line == Line::Before {
            self.line = Line::First;
        }
        self.has_zero |= self.column == Column::Start && bytes.first() == Some(&b'0');
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let (text, rest) = bytes.split_at(end.map_or(bytes.len(), |end| end + 1));
        self.has_fragment |= self.line == Line::First && text.contains(&b'#');
        self.column = Column::Within;
        if end.is_some() {
            self.line = Line::Later;
            self.column = Column::Start;
        }
        rest
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Uri;

    use super::RequestHeads;

    /// Gives `bytes` in pieces of `size` and answers how many pass before the headers end.
    fn head(heads: &RequestHeads, bytes: &[u8], size: usize) -> usize {
        let pieces = bytes.chunks(size);
        pieces.map_while(|piece| heads.pass(piece)).sum()
    }

    #[test]
    fn a_request_ends_with_its_headers_however_it_arrives() {
        for end in ["\r\n\r\n", "\n\n", "\r\n\n", "\n\r\n"] {
            for before in ["", "\r\n", "\n\r\n\r\n"] {
                let request = format!("{before}GET /a HTTP/1.1{end}");
                let all = format!("{request}GET /b#c HTTP/1.1\r\n\r\n");
                for size in 1..=all.len() {
                    let heads = RequestHeads::default();
                    let passed = head(&heads, all.as_bytes(), size);
                    assert_eq!(passed, request.len(), "{all:?} {size}");
                    assert!(!heads.begin(Some(0)), "{all:?} {size}");
                }
            }
        }
    }

    #[test]
    fn a_fragment_counts_in_the_first_line_only() {
        for (request, expected) in [
            ("GET /a#b HTTP/1.1\r\nhost: h\r\n\r\n", true),
            ("\r\nGET /a# HTTP/1.1\r\n\r\n", true),
            ("GET /a?b#c HTTP/1.1\n\n", true),
            ("GET http://h#/a HTTP/1.1\r\n\r\n", true),
            ("GET /a%23b HTTP/1.1\r\nreferer: /a#b\r\n\r\n", false),
        ] {
            for size in 1..=request.len() {
                let heads = RequestHeads::default();
                assert_eq!(head(&heads, request.as_bytes(), size), request.len());
                assert_eq!(heads.begin(Some(0)), expected, "{request:?} {size}");
            }
        }
    }

    #[test]
    fn a_body_is_not_looked_at_and_the_request_after_it_is() {
        let request = b"PUT / HTTP/1.1\r\ncontent-length: 21\r\n\r\n";
        let body = b"\r\n\r\nGET /a#b HTTP/1.1";
        let next = b"GET /a#b HTTP/1.1\r\n\r\n";
        let heads = RequestHeads::default();
        assert_eq!(heads.pass(request), Some(request.len()));
        assert!(!heads.begin(Some(body.len() as u64)));
        let both = [&body[..], next].concat();
        assert_eq!(heads.pass(&both), Some(body.len()));
        assert_eq!(heads.pass(next), Some(next.len()));
        assert!(heads.begin(Some(0)));
    }

    #[test]
    fn a_body_in_chunks_is_not_taken_for_the_request_after_it() {
        let chunks = b"2b;#\r\n#\r\n\r\nGET /a#b HTTP/1.1\r\nhost: h\r\n\r\n\n#\r\n\r\n\n\r\n0\r\nx: #\r\n\r\n";
        for (next, expected) in [
            ("GET /a HTTP/1.1\r\nx: #\r\n\r\n", false),
            ("\r\nGET /a#b HTTP/1.1\r\nhost: h\r\n\r\n", true),
        ] {
            let all = [&chunks[..], next.as_bytes()].concat();
            for size in 1..=all.len() {
                let heads = RequestHeads::default();
                heads.pass(b"PUT / HTTP/1.1\r\n\r\n").unwrap();
                assert!(!heads.begin(None));
                // As the parser asks: whatever did not pass comes again.
                let mut rest = &all[..];
                while !rest.is_empty() {
                    let passed = heads.pass(&rest[..size.min(rest.len())]).unwrap();
                    assert!(passed > 0);
                    rest = &rest[passed..];
                }
                assert_eq!(heads.begin(Some(0)), expected, "{next:?} {size}");
            }
        }
    }

    /// Otherwise a body of many empty lines would reach the parser in as many pieces.
    #[test]
    fn a_body_in_chunks_is_stopped_only_where_it_may_end() {
        for (body, expected) in [
            ("6\r\nx\n\ny\n\n\r\n\r\nmore", 17),
            ("6\r\nx\n\n\r\n0\r\n\r\nGET / HTTP/1.1", 13),
            ("6\r\nx\n\n\r\n00;a=b\r\nx: y\r\n\r\nGET / HTTP/1.1", 24),
            ("0\r\n\r\nGET / HTTP/1.1", 5),
        ] {
            let heads = RequestHeads::default();
            heads.pass(b"PUT / HTTP/1.1\r\n\r\n").unwrap();
            heads.begin(None);
            assert_eq!(heads.pass(body.as_bytes()), Some(expected), "{body:?}");
        }
    }

    #[test]
    fn a_request_that_does_not_follow_the_end_of_a_body_is_refused() {
        let heads = RequestHeads::default();
        heads.pass(b"PUT / HTTP/1.1\r\n\r\n").unwrap();
        heads.begin(None);
        heads.pass(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        assert!(heads.begin(Some(0)));
    }

    #[test]
    fn a_request_that_was_not_seen_whole_is_refused() {
        let heads = RequestHeads::default();
        heads.pass(b"GET / HTTP/1.1\r\n").unwrap();
        assert!(heads.begin(Some(0)));
    }

    #[test]
    fn a_whole_request_has_to_be_begun_before_more_is_given() {
        let heads = RequestHeads::default();
        assert_eq!(heads.pass(b"GET / HTTP/1.1\r\n\r\nGET"), Some(18));
        assert_eq!(heads.pass(b"GET"), None);
    }

    /// Everything else in a target reaches the routes as it was sent or is refused: `#` is the only byte
    /// after which the rest is dropped.
    #[test]
    fn a_target_is_changed_by_nothing_but_a_fragment() {
        for byte in 0..=u8::MAX {
            for target in [&b"/a_/../b"[..], b"/a?b_/../c", b"/_", b"/a_"] {
                let sent: Vec<_> = target
                    .iter()
                    .map(|b| if *b == b'_' { byte } else { *b })
                    .collect();
                let Ok(read) = Uri::try_from(&sent[..]) else {
                    continue;
                };
                let shown = read.path_and_query().map(|shown| shown.as_str().as_bytes());
                assert_eq!(
                    shown == Some(&sent[..]),
                    byte != b'#',
                    "{:?}",
                    sent.escape_ascii().to_string()
                );
            }
        }
        let read = Uri::try_from("/ä/日?ö").unwrap();
        assert_eq!((read.path(), read.query()), ("/ä/日", Some("ö")));
    }
}
