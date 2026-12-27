//! Reads the bodies of the JSON routes, within their limits.

use std::time::Duration;

use fdash_application::ports::RequestMeta;
use fdash_domain::{DomainError, DomainErrorCode};
use fdash_json::Json;
use futures_util::StreamExt as _;
use tokio::time::timeout;

use super::incoming_body::IncomingBody;

/// Why the body of a request is not read as one of the API. The contract of the route is not even asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BodyRefusal {
    NoContentType,
    ContentType,
    TooLarge,
    NoJson,
    /// The client went away before its end.
    Incomplete,
    /// It neither began nor ended.
    Missing,
}

impl BodyRefusal {
    /// What is wrong, and never what the body holds.
    pub(super) fn to_error(self) -> DomainError {
        let (reason, problem) = match self {
            Self::NoContentType => ("noContentType", "its body has no Content-Type"),
            Self::ContentType => ("contentType", "its Content-Type is not application/json"),
            Self::TooLarge => ("tooLarge", "its body is too large"),
            Self::NoJson => ("noJson", "its body is not valid JSON"),
            Self::Incomplete => ("incomplete", "its body ended early"),
            Self::Missing => ("missing", "its body did not come in time"),
        };
        let message = format!("Malformed request: {problem}");
        DomainError::new(DomainErrorCode::ValidationError, message)
            .with_details([("reason", reason.into())])
    }
}

/// The most bytes of a body when its route sets no limit of its own (`bodyLimitBytes`).
pub(super) const DEFAULT_BODY_LIMIT: u64 = 1024 * 1024;

/// How long a request that does not name the type of its body may leave open whether it has one.
const UNTYPED_BODY_WAIT: Duration = Duration::from_secs(10);

/// The JSON body of a changing request, or nothing when it has none.
pub(super) async fn read_json(
    request: &RequestMeta,
    mut body: IncomingBody,
    limit: u64,
) -> Result<Option<Json>, BodyRefusal> {
    let header = |name| request.values(name).next();
    let length = header("content-length");
    let Some(content_type) = header("content-type") else {
        if !matches!(length, None | Some("0")) {
            return Err(BodyRefusal::NoContentType);
        }
        let ended = timeout(UNTYPED_BODY_WAIT, ends_empty(&mut body)).await;
        return ended.unwrap_or(Err(BodyRefusal::Missing)).map(|()| None);
    };
    let is_text = match media_type(content_type).as_str() {
        "application/json" => false,
        // Fastify reads it as a text, and no contract takes one.
        "text/plain" => true,
        _ => return Err(BodyRefusal::ContentType),
    };
    let announced = length.and_then(|length| length.parse::<u64>().ok());
    if announced.is_some_and(|length| length > limit) {
        return Err(BodyRefusal::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|_| BodyRefusal::Incomplete)?;
        let length = u64::try_from(bytes.len() + chunk.len());
        if length.is_ok_and(|length| length > limit) {
            return Err(BodyRefusal::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&bytes);
    if is_text {
        return Ok(Some(text.into_owned().into()));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Json::parse(text).map(Some).map_err(|_| BodyRefusal::NoJson)
}

/// Whether a body ends without a byte. Its headers do not say so: a proxy that takes HTTP/2 passes a request without a
/// body on as one whose body comes in pieces (`Transfer-Encoding: chunked`), and then sends none. Reads up to the first
/// byte only.
async fn ends_empty(body: &mut IncomingBody) -> Result<(), BodyRefusal> {
    while let Some(chunk) = body.next().await {
        if !chunk.map_err(|_| BodyRefusal::Incomplete)?.is_empty() {
            return Err(BodyRefusal::NoContentType);
        }
    }
    Ok(())
}

/// The type of a `Content-Type` header, without its parameters.
fn media_type(header: &str) -> String {
    let media_type = header.split(';').next().unwrap_or_default();
    media_type.trim().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use axum::body::{Body, Bytes};
    use fdash_application::ports::RequestMeta;
    use fdash_json::Json;
    use futures_util::{StreamExt as _, stream};
    use tokio::time::Instant;

    use super::{BodyRefusal, IncomingBody, UNTYPED_BODY_WAIT, read_json};

    async fn read(
        headers: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Result<Option<Json>, BodyRefusal> {
        let headers = headers.iter();
        let headers = headers.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        let request = RequestMeta {
            headers: headers.collect(),
            remote_address: None,
        };
        read_json(&request, IncomingBody::new(body.into()), 8).await
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_request_without_a_type_must_have_no_body() {
        assert_eq!(read(&[], "").await, Ok(None));
        assert_eq!(read(&[("content-length", "0")], "").await, Ok(None));
        let refused = Err(BodyRefusal::NoContentType);
        let announced = [("content-length", "2")];
        assert_eq!(read(&announced, "{}").await, refused);
        let chunked = [("transfer-encoding", "chunked")];
        assert_eq!(read(&chunked, "{}").await, refused);
    }

    /// A body in these pieces, with more to come for ever when it does not end.
    fn pieces(pieces: &'static [&'static str], ends: bool) -> Body {
        let pieces = pieces
            .iter()
            .map(|piece| Ok(Bytes::from_static(piece.as_bytes())));
        let rest = stream::once(async move {
            if !ends {
                pending::<()>().await;
            }
            Ok::<_, axum::Error>(Bytes::new())
        });
        Body::from_stream(stream::iter(pieces).chain(rest))
    }

    #[tokio::test(start_paused = true)]
    async fn what_comes_says_whether_a_body_in_pieces_is_none() {
        let chunked = [("transfer-encoding", "chunked")];
        assert_eq!(read(&chunked, pieces(&[], true)).await, Ok(None));
        assert_eq!(read(&chunked, pieces(&["", ""], true)).await, Ok(None));
        // Nothing is read behind the first byte.
        let start = Instant::now();
        let begun = read(&chunked, pieces(&["", "{"], false)).await;
        assert_eq!(begun, Err(BodyRefusal::NoContentType));
        assert_eq!(start.elapsed().as_secs(), 0);
        let never = read(&chunked, pieces(&[""], false)).await;
        assert_eq!(never, Err(BodyRefusal::Missing));
        assert_eq!(start.elapsed().as_secs(), UNTYPED_BODY_WAIT.as_secs());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn reads_json_and_hands_on_plain_text() {
        let empty = Json::parse("{}").unwrap();
        for content_type in ["application/json", "Application/JSON; charset=utf-8"] {
            let read = read(&[("content-type", content_type)], "{}").await;
            assert_eq!(read, Ok(Some(empty.clone())), "{content_type}");
        }
        let json = [("content-type", "application/json")];
        assert_eq!(read(&json, "\u{feff}{}").await, Ok(Some(empty)));
        let text = read(&[("content-type", "text/plain")], "{}").await;
        assert_eq!(text, Ok(Some("{}".into())));
        for content_type in [
            "text/xml",
            "application/jsonx",
            "application/problem+json",
            "",
        ] {
            let read = read(&[("content-type", content_type)], "{}").await;
            assert_eq!(read, Err(BodyRefusal::ContentType), "{content_type}");
        }
        for broken in ["", "{", "{}x"] {
            let read = read(&json, broken).await;
            assert_eq!(read, Err(BodyRefusal::NoJson), "{broken}");
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn refuses_a_body_over_the_limit_announced_or_not() {
        let json = ("content-type", "application/json");
        assert!(read(&[json], "[1,2,34]").await.is_ok());
        let refused = Err(BodyRefusal::TooLarge);
        assert_eq!(read(&[json], "[1,2,345]").await, refused);
        let announced = [json, ("content-length", "9")];
        assert_eq!(read(&announced, "{}").await, refused);
    }
}
