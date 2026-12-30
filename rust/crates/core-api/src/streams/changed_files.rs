//! Sends the original of a kept changed file (ADR-0061).

use fdash_contracts::IdParams;
use fdash_domain::{ChangedFileId, DomainError};

use super::failed;
use super::request::StreamRequest;
use super::response::{ResponseBody, StreamResponse};
use crate::dispatch::Context;
use crate::wire::sha256_text;

/// `GET /changed-files/:id/original`: the bytes that the steps begin from, for the app itself.
pub(super) async fn original(api: &Context, request: StreamRequest) -> StreamResponse {
    let answer = bytes(api, request).await;
    answer.unwrap_or_else(|error| failed(api, &error))
}

async fn bytes(api: &Context, request: StreamRequest) -> Result<StreamResponse, DomainError> {
    let head = request.head;
    let (mut input, _) = request.prepared(api).await?;
    let id = input.params::<IdParams>()?.id;
    let id = ChangedFileId::parse(&id)?;
    let read = &api.use_cases.read_changed_original;
    let (original, bytes) = read.execute(input.caller()?, &id).await?;
    let body = if head {
        ResponseBody::Empty
    } else {
        ResponseBody::Whole(bytes.into())
    };
    // A save makes another original, and the text must not stay in a cache.
    Ok(StreamResponse::new(200, body)
        .with("content-type", "application/octet-stream")
        .with("cache-control", "no-store")
        .with("etag", format!("\"{}\"", sha256_text(&original.sha256))))
}
