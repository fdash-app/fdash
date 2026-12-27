//! JSON leaves the server compressed for clients that take it (ADR-0057), and so do the files of the
//! web app and of plugin pages. Files of the user stay as they are: their length is known.

use std::io::{self, Write as _};

use axum::body::Bytes;
use fdash_application::ports::{ByteSource, RequestMeta};
use fdash_core_api::{ResponseBody, StreamResponse};
use fdash_domain::{DomainError, DomainErrorCode};
use flate2::Compression;
use flate2::write::GzEncoder;
use futures_util::{StreamExt as _, stream};

/// A smaller body hardly shrinks.
const MIN_BYTES: usize = 1024;
/// A larger file stays as it is: it would keep a processor busy for longer than about a tenth of a second.
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
/// How much is compressed at a time: other requests of the thread get their turn in between.
const PIECE_BYTES: usize = 64 * 1024;

/// `answer` in gzip when it is JSON and `request` allows it. What a stream sends arrives as soon as before.
pub(super) fn compressed(answer: StreamResponse, request: &RequestMeta) -> StreamResponse {
    if !is_json(&answer) {
        return answer;
    }
    let answer = answer.with("vary", "accept-encoding");
    if !is_accepted(request) {
        return answer;
    }
    let StreamResponse {
        status,
        headers,
        body,
    } = answer;
    let (body, is_packed) = match body {
        ResponseBody::Whole(text) if text.len() >= MIN_BYTES => (packed(pieces(text), false), true),
        ResponseBody::Stream(source) => (packed(source, true), true),
        body => (body, false),
    };
    let answer = StreamResponse {
        status,
        headers,
        body,
    };
    if is_packed {
        answer.with("content-encoding", "gzip")
    } else {
        answer
    }
}

/// `answer` in gzip when it is a whole file of a type that shrinks and `request` allows it. It is packed while it is read,
/// piece by piece, so its new length is not told, and nobody may ask for a part of it. A `HEAD` gets the headers of the `GET`.
/// Only for files of fdash itself, which are the same for everybody.
pub(super) fn compressed_file(answer: StreamResponse, request: &RequestMeta) -> StreamResponse {
    let varies = match answer.status {
        200 => is_file_to_pack(&answer),
        // These name what the whole file would.
        206 => shrinks(&answer),
        304 => true,
        _ => false,
    };
    if !varies {
        return answer;
    }
    let mut answer = answer.with("vary", "accept-encoding");
    if answer.status != 200 || !is_accepted(request) {
        return answer;
    }
    answer.headers.remove("content-length");
    answer.headers.remove("accept-ranges");
    answer.body = match answer.body {
        ResponseBody::Empty => ResponseBody::Empty,
        ResponseBody::Whole(bytes) => packed(pieces(bytes), false),
        ResponseBody::Stream(source) => packed(source, false),
    };
    answer.with("content-encoding", "gzip")
}

fn shrinks(answer: &StreamResponse) -> bool {
    matches!(
        kind_of(answer),
        "text/html"
            | "text/javascript"
            | "text/css"
            | "text/plain"
            | "application/json"
            | "application/wasm"
            | "image/svg+xml"
    )
}

fn is_file_to_pack(answer: &StreamResponse) -> bool {
    let length = if let ResponseBody::Whole(bytes) = &answer.body {
        u64::try_from(bytes.len()).ok()
    } else {
        let length = answer.headers.get("content-length");
        length.and_then(|length| length.parse().ok())
    };
    let min = u64::try_from(MIN_BYTES).unwrap_or(u64::MAX);
    shrinks(answer) && length.is_some_and(|length| (min..=MAX_FILE_BYTES).contains(&length))
}

/// An answer that says its length or its range is a file, also when it holds JSON; one with an encoding is packed already.
fn is_json(answer: &StreamResponse) -> bool {
    let is_there = |name| answer.headers.get(name).is_some();
    matches!(kind_of(answer), "application/json" | "application/x-ndjson")
        && !is_there("content-length")
        && !is_there("content-range")
        && !is_there("content-encoding")
}

/// The content type without its parameters.
fn kind_of(answer: &StreamResponse) -> &str {
    let kind = answer.headers.get("content-type").unwrap_or_default();
    kind.split(';').next().unwrap_or_default()
}

fn is_accepted(request: &RequestMeta) -> bool {
    let mut headers = request.headers.iter();
    let accepted = headers.find(|(name, _)| name == "accept-encoding");
    accepted.is_some_and(|(_, accepted)| takes_gzip(accepted))
}

/// Whether `accept-encoding` names gzip and does not refuse it with a weight of zero.
fn takes_gzip(accepted: &str) -> bool {
    accepted.split(',').any(|coding| {
        let mut parts = coding.split(';').map(str::trim);
        let is_gzip = parts
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("gzip"));
        let weight = parts.find_map(|part| part.strip_prefix("q="));
        let is_refused = weight.is_some_and(|weight| weight.parse::<f32>().is_ok_and(|q| q <= 0.0));
        is_gzip && !is_refused
    })
}

fn pieces(text: Bytes) -> ByteSource {
    let pieces = stream::unfold(text, |mut rest| async move {
        let piece = rest.split_to(rest.len().min(PIECE_BYTES));
        (!piece.is_empty()).then_some((Ok(piece), rest))
    });
    pieces.boxed()
}

/// With `at_once` every item of `source` can be unpacked when it arrives, without waiting for the next.
fn packed(source: ByteSource, at_once: bool) -> ResponseBody {
    let encoder = GzEncoder::new(Vec::new(), Compression::fast());
    let state = Some((source, encoder));
    let packed = stream::unfold(state, move |state| async move {
        let (mut source, mut encoder) = state?;
        Some(match source.next().await {
            Some(Ok(bytes)) => match add(&mut encoder, &bytes, at_once) {
                Ok(packed) => (Ok(packed), Some((source, encoder))),
                Err(error) => (Err(failed(&error)), None),
            },
            Some(Err(error)) => (Err(error), None),
            None => (
                encoder
                    .finish()
                    .map(Bytes::from)
                    .map_err(|error| failed(&error)),
                None,
            ),
        })
    });
    // The encoder keeps small pieces for itself.
    let packed = packed.filter(|bytes| {
        let is_something = !bytes.as_ref().is_ok_and(Bytes::is_empty);
        std::future::ready(is_something)
    });
    ResponseBody::Stream(packed.boxed())
}

fn add(encoder: &mut GzEncoder<Vec<u8>>, bytes: &Bytes, at_once: bool) -> io::Result<Bytes> {
    encoder.write_all(bytes)?;
    if at_once {
        encoder.flush()?;
    }
    Ok(std::mem::take(encoder.get_mut()).into())
}

/// Writing into memory does not fail; a body that did would end short.
fn failed(error: &io::Error) -> DomainError {
    DomainError::new(DomainErrorCode::IoError, error.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use axum::body::Bytes;
    use fdash_application::ports::{RequestMeta, byte_source};
    use fdash_core_api::{ResponseBody, StreamResponse};
    use flate2::read::GzDecoder;
    use futures_util::{FutureExt as _, StreamExt as _, stream};

    use super::{MAX_FILE_BYTES, compressed, compressed_file, takes_gzip};

    fn asking(encoding: &str) -> RequestMeta {
        let headers = [("accept-encoding".to_owned(), encoding.to_owned())];
        RequestMeta {
            headers: headers.into_iter().collect(),
            remote_address: None,
        }
    }

    fn json(body: ResponseBody) -> StreamResponse {
        StreamResponse::new(200, body).with("content-type", "application/json; charset=utf-8")
    }

    async fn bytes_of(body: ResponseBody) -> Vec<u8> {
        let ResponseBody::Stream(body) = body else {
            panic!("not a stream: {body:?}");
        };
        let pieces: Vec<Bytes> = body.map(Result::unwrap).collect().await;
        pieces.concat()
    }

    #[tokio::test]
    async fn the_text_of_an_answer_is_the_same_after_unpacking_and_smaller_before() {
        let text = "[\"photo.jpg\"]".repeat(20_000);
        let answer = json(ResponseBody::Whole(text.clone().into()));
        let answer = compressed(answer, &asking("br, gzip"));
        assert_eq!(answer.headers.get("content-encoding"), Some("gzip"));
        assert_eq!(answer.headers.get("vary"), Some("accept-encoding"));
        let packed = bytes_of(answer.body).await;
        assert!(packed.len() < text.len() / 10, "{} bytes", packed.len());
        let mut unpacked = String::new();
        GzDecoder::new(&*packed)
            .read_to_string(&mut unpacked)
            .unwrap();
        assert_eq!(unpacked, text);
    }

    #[tokio::test]
    async fn a_line_can_be_read_before_the_next_one_is_there() {
        let first = stream::iter([Ok(Bytes::from("{\"a\":1}\n"))]);
        let lines = ResponseBody::Stream(first.chain(stream::pending()).boxed());
        let lines = StreamResponse::new(200, lines).with("content-type", "application/x-ndjson");
        let ResponseBody::Stream(mut packed) = compressed(lines, &asking("gzip")).body else {
            panic!("not a stream");
        };
        let piece = packed.next().await.unwrap().unwrap();
        let mut line = [0; 8];
        GzDecoder::new(&*piece).read_exact(&mut line).unwrap();
        assert_eq!(&line, b"{\"a\":1}\n");
        assert!(packed.next().now_or_never().is_none());
    }

    #[test]
    fn small_answers_files_and_clients_without_gzip_get_plain_bytes() {
        let large = || ResponseBody::Whole(vec![b' '; 5000].into());
        let is_plain = |answer: StreamResponse, encoding: &str| {
            let answer = compressed(answer, &asking(encoding));
            answer.headers.get("content-encoding").is_none()
        };
        assert!(!is_plain(json(large()), "gzip"));
        assert!(is_plain(json(large()), "br"));
        assert!(is_plain(json(ResponseBody::Whole("{}".into())), "gzip"));
        let file = json(ResponseBody::Stream(byte_source("{}"))).with("content-length", "2");
        assert!(is_plain(file, "gzip"));
        let page = StreamResponse::new(200, large()).with("content-type", "text/html");
        assert!(is_plain(page, "gzip"));
    }

    fn file(kind: &'static str, length: u64) -> StreamResponse {
        let text = "a".repeat(5000);
        StreamResponse::new(200, ResponseBody::Stream(byte_source(text)))
            .with("content-type", kind)
            .with("content-length", length.to_string())
    }

    #[tokio::test]
    async fn a_file_is_packed_once_and_tells_no_length() {
        for kind in [
            "text/javascript; charset=utf-8",
            "application/json",
            "application/wasm",
        ] {
            let answer = compressed_file(file(kind, 5000), &asking("gzip"));
            let answer = compressed(answer, &asking("gzip"));
            assert_eq!(answer.headers.get("content-encoding"), Some("gzip"));
            assert_eq!(answer.headers.get("vary"), Some("accept-encoding"));
            assert_eq!(answer.headers.get("content-length"), None);
            let packed = bytes_of(answer.body).await;
            let mut unpacked = String::new();
            GzDecoder::new(&*packed)
                .read_to_string(&mut unpacked)
                .unwrap();
            assert_eq!(unpacked, "a".repeat(5000), "{kind}");
        }
    }

    #[test]
    fn files_that_are_packed_small_or_large_and_errors_stay_as_they_are() {
        let stays = |answer: StreamResponse| {
            let answer = compressed_file(answer, &asking("gzip"));
            answer.headers.get("content-encoding").is_none()
                && answer.headers.get("vary").is_none()
                && answer.headers.get("content-length").is_some()
        };
        assert!(!stays(file("text/css", MAX_FILE_BYTES)));
        assert!(stays(file("text/css", MAX_FILE_BYTES + 1)));
        assert!(stays(file("text/css", 1023)));
        assert!(stays(file("image/png", 5000)));
        assert!(stays(file("font/woff2", 5000)));
        let mut error = file("application/json", 5000);
        error.status = 404;
        assert!(stays(error));
    }

    #[test]
    fn gzip_counts_as_taken_unless_its_weight_is_zero() {
        assert!(takes_gzip("gzip, deflate, br, zstd"));
        assert!(takes_gzip("br;q=1.0, GZIP;q=0.8"));
        assert!(!takes_gzip("gzip;q=0, br"));
        assert!(!takes_gzip("identity"));
        assert!(!takes_gzip(""));
    }
}
