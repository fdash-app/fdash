//! The answers of the scans of text files: JSON lines, sent as they come (ADR-0051).

use std::num::NonZeroU64;

use fdash_application::ports::{ByteSource, TextMatch};
use fdash_application::text_scans::{ScanNews, ScanNewsStream, TextAt};
use fdash_application::use_cases::{ScanOf, TextFinding, TextLineFound, TextQuery};
use fdash_contracts::{
    ErrorBody, FileLinesQuery, FileMatchesQuery, TEXT_MATCHES_MAX, TextDirection, TextLinesItem,
    TextLinesItemEnd, TextLinesItemError, TextLinesItemLine, TextLinesItemProgress, TextLinesQuery,
    TextMatchCase, TextMatchesItem, TextMatchesItemEnd, TextMatchesItemError, TextMatchesItemMatch,
    TextMatchesItemPart, TextMatchesItemProgress, TextMatchesQuery, Wire,
};
use fdash_domain::{DomainError, DomainErrorCode};
use fdash_encodings::TextEncoding;
use futures_util::{StreamExt as _, stream};

use super::failed;
use super::json_lines::{json_lines, lines_of};
use super::request::StreamRequest;
use super::response::{ResponseBody, StreamResponse};
use super::security_headers::{CAPABILITY_CONTENT_HEADERS, CONTENT_HEADERS};
use crate::dispatch::Context;
use crate::mapping::path_from_query;
use crate::wire::text_encoding_from_dto;

/// What a query of either route searches for.
struct Asked<'a> {
    query: String,
    match_case: Option<TextMatchCase>,
    from: Option<&'a str>,
    to: Option<&'a str>,
    direction: Option<TextDirection>,
    limit: &'a str,
}

fn text_query(asked: Asked<'_>) -> Result<TextQuery, DomainError> {
    let limit = number(asked.limit)?;
    if limit > TEXT_MATCHES_MAX {
        return Err(invalid("This is more than one answer has"));
    }
    Ok(TextQuery {
        match_case: asked.match_case == Some(TextMatchCase::True),
        from: asked.from.map(number).transpose()?,
        to: asked.to.map(number).transpose()?,
        is_back: asked.direction == Some(TextDirection::Back),
        limit: NonZeroU64::new(limit),
        query: asked.query,
    })
}

/// `GET /public/files/text/lines`: the line at a byte, or where a line begins, of the file of a token.
pub(super) async fn text_lines(api: &Context, request: StreamRequest) -> StreamResponse {
    let answer = async {
        let head = request.head;
        let (mut input, _) = request.prepared(api).await?;
        let query = input.query::<TextLinesQuery>()?;
        let at = line_asked(query.byte.as_deref(), query.line.as_deref())?;
        let encoding = text_encoding_from_dto(query.encoding);
        lines(api, head, ScanOf::Token(&query.token), encoding, at).await
    };
    let answer = answer.await.unwrap_or_else(|error| failed(api, &error));
    answer.with_all(CAPABILITY_CONTENT_HEADERS)
}

/// `GET /fs/lines`: the same, of a file the caller may read.
pub(super) async fn file_lines(api: &Context, request: StreamRequest) -> StreamResponse {
    let answer = async {
        let head = request.head;
        let (mut input, _) = request.prepared(api).await?;
        let query = input.query::<FileLinesQuery>()?;
        let at = line_asked(query.byte.as_deref(), query.line.as_deref())?;
        let encoding = text_encoding_from_dto(query.encoding);
        let of = ScanOf::File {
            identity: input.caller()?,
            plugin_id: &query.plugin,
            path: &path_from_query(&query.path)?,
        };
        lines(api, head, of, encoding, at).await
    };
    let answer = answer.await.unwrap_or_else(|error| failed(api, &error));
    answer.with_all(CONTENT_HEADERS)
}

fn line_asked(byte: Option<&str>, line: Option<&str>) -> Result<TextAt, DomainError> {
    match (byte, line) {
        (Some(byte), None) => Ok(TextAt::Byte(number(byte)?)),
        (None, Some(line)) => Ok(TextAt::Line(number(line)?)),
        _ => Err(invalid("Give either a byte or a line")),
    }
}

async fn lines(
    api: &Context,
    head: bool,
    of: ScanOf<'_>,
    encoding: TextEncoding,
    at: TextAt,
) -> Result<StreamResponse, DomainError> {
    if head {
        // Without a scan nothing is known.
        return Ok(json_lines(ResponseBody::Empty));
    }
    let news = api.use_cases.read_text_lines.execute(of, encoding, at);
    let news = news.await?;
    let found = |TextLineFound { line, size }| {
        let line = TextLinesItemLine {
            line: line.line,
            byte: line.byte,
            lines: line.lines,
        };
        let end = TextLinesItemEnd { size };
        [TextLinesItem::Line(line), TextLinesItem::End(end)]
    };
    let body = told(api, news, move |news| match news {
        Ok(ScanNews::Waiting) => vec![TextLinesItem::Waiting],
        Ok(ScanNews::Progress { read, of }) => {
            vec![TextLinesItem::Progress(TextLinesItemProgress { read, of })]
        }
        Ok(ScanNews::Found(line)) => found(line).into(),
        Err(error) => vec![TextLinesItem::Error(TextLinesItemError { error })],
    });
    Ok(json_lines(ResponseBody::Stream(body.await?)))
}

/// `GET /public/files/text/matches`: where a text is found, or how often in each part, in the file of a token.
pub(super) async fn text_matches(api: &Context, request: StreamRequest) -> StreamResponse {
    let answer = async {
        let head = request.head;
        let (mut input, _) = request.prepared(api).await?;
        let query = input.query::<TextMatchesQuery>()?;
        let wanted = text_query(Asked {
            query: query.query.to_string_lossy().into_owned(),
            match_case: query.match_case,
            from: query.from.as_deref(),
            to: query.to.as_deref(),
            direction: query.direction,
            limit: &query.limit,
        })?;
        let encoding = text_encoding_from_dto(query.encoding);
        matches(api, head, ScanOf::Token(&query.token), encoding, wanted).await
    };
    let answer = answer.await.unwrap_or_else(|error| failed(api, &error));
    answer.with_all(CAPABILITY_CONTENT_HEADERS)
}

/// `GET /fs/matches`: the same, in a file the caller may read.
pub(super) async fn file_matches(api: &Context, request: StreamRequest) -> StreamResponse {
    let answer = async {
        let head = request.head;
        let (mut input, _) = request.prepared(api).await?;
        let query = input.query::<FileMatchesQuery>()?;
        let wanted = text_query(Asked {
            query: query.query.to_string_lossy().into_owned(),
            match_case: query.match_case,
            from: query.from.as_deref(),
            to: query.to.as_deref(),
            direction: query.direction,
            limit: &query.limit,
        })?;
        let encoding = text_encoding_from_dto(query.encoding);
        let of = ScanOf::File {
            identity: input.caller()?,
            plugin_id: &query.plugin,
            path: &path_from_query(&query.path)?,
        };
        matches(api, head, of, encoding, wanted).await
    };
    let answer = answer.await.unwrap_or_else(|error| failed(api, &error));
    answer.with_all(CONTENT_HEADERS)
}

async fn matches(
    api: &Context,
    head: bool,
    of: ScanOf<'_>,
    encoding: TextEncoding,
    wanted: TextQuery,
) -> Result<StreamResponse, DomainError> {
    if head {
        return Ok(json_lines(ResponseBody::Empty));
    }
    let news = api
        .use_cases
        .read_text_matches
        .execute(of, encoding, wanted);
    let news = news.await?;
    let body = told(api, news, |news| {
        vec![match news {
            Ok(ScanNews::Waiting) => TextMatchesItem::Waiting,
            Ok(ScanNews::Progress { read, of }) => {
                TextMatchesItem::Progress(TextMatchesItemProgress { read, of })
            }
            Ok(ScanNews::Found(found)) => match_item(found),
            Err(error) => TextMatchesItem::Error(TextMatchesItemError { error }),
        }]
    });
    Ok(json_lines(ResponseBody::Stream(body.await?)))
}

const fn match_item(found: TextFinding) -> TextMatchesItem {
    match found {
        TextFinding::Match(TextMatch { byte, bytes }) => {
            TextMatchesItem::Match(TextMatchesItemMatch { byte, bytes })
        }
        TextFinding::Part {
            byte,
            bytes,
            matches,
        } => TextMatchesItem::Part(TextMatchesItemPart {
            byte,
            bytes,
            matches,
        }),
        TextFinding::End { size, matches } => {
            TextMatchesItem::End(TextMatchesItemEnd { size, matches })
        }
    }
}

/// What a scan tells as lines of JSON. A failure before anything else is one of the request.
async fn told<T: Send + 'static, Item: Wire>(
    api: &Context,
    mut news: ScanNewsStream<T>,
    items_of: impl Fn(Result<ScanNews<T>, ErrorBody>) -> Vec<Item> + Send + 'static,
) -> Result<ByteSource, DomainError> {
    let first = news.next().await.transpose()?;
    let errors = api.errors.clone();
    let told = stream::iter(first.map(Ok)).chain(news).map(move |news| {
        let news = news.map_err(|error| errors.body(&error).error);
        Ok(lines_of(&items_of(news)))
    });
    Ok(told.boxed())
}

/// The schema of the query allows only digits.
fn number(text: &str) -> Result<u64, DomainError> {
    text.parse()
        .map_err(|_| invalid("A place in a file is a number"))
}

fn invalid(message: &str) -> DomainError {
    DomainError::new(DomainErrorCode::ValidationError, message)
}
