//! The calls under way: which exchange an answer belongs to, and the file contents being read.

use std::collections::HashMap;

use fdash_app_model::{CoreFailure, CoreReply, CoreRequest, Exchange, TEXT_LIMIT};
use fdash_contracts::{
    DesktopClientMessage, DesktopClientMessageCall, DesktopClientMessageCallRequest,
    DesktopCoreMessageReplyOutcome, DesktopLinkClientMessage, DesktopLinkClientMessageSchemeCancel,
    DesktopLinkClientMessageSchemeRequest, DesktopLinkCoreMessageSchemeHead, Wire as _,
};

/// What to send for a call.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// A text of the window.
    Text(String),
    Message(DesktopLinkClientMessage),
}

/// The content of a file while it comes.
#[derive(Debug)]
struct Content {
    is_error: bool,
    stream: Option<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct Exchanges {
    calls: HashMap<u64, Exchange>,
    contents: HashMap<u64, Content>,
}

pub(crate) type Reply = (u64, Result<CoreReply, CoreFailure>);

impl Exchanges {
    pub fn begin(&mut self, call: u64, exchange: Exchange) -> Outgoing {
        let request = request_of(call, &exchange);
        self.calls.insert(call, exchange);
        request
    }

    /// Takes an answer; either it is the reply, or the next request of the same call follows.
    pub fn answered(
        &mut self,
        call: u64,
        outcome: DesktopCoreMessageReplyOutcome,
    ) -> Option<Result<Reply, Outgoing>> {
        let mut exchange = self.calls.remove(&call)?;
        let value = match outcome {
            DesktopCoreMessageReplyOutcome::OkTrue(answer) => answer.value,
            DesktopCoreMessageReplyOutcome::OkFalse(answer) => {
                return Some(Ok((call, Err(CoreFailure::of(&answer.error)))));
            }
        };
        match exchange.answer(value) {
            Some(result) => Some(Ok((call, result))),
            None => Some(Err(self.begin(call, exchange))),
        }
    }

    /// The head of a file's content; the reply at once when no body follows.
    pub fn head(&mut self, head: &DesktopLinkCoreMessageSchemeHead) -> Option<Reply> {
        let content = Content {
            is_error: head.status >= 400,
            stream: head.body.and_then(|stream| u32::try_from(stream).ok()),
        };
        self.calls.remove(&head.id)?;
        let has_body = content.stream.is_some();
        self.contents.insert(head.id, content);
        if has_body {
            None
        } else {
            self.finish(head.id, &[])
        }
    }

    /// The call whose content a stream carries.
    pub fn content_of(&self, stream: u32) -> Option<u64> {
        let mut contents = self.contents.iter();
        contents
            .find(|(_, content)| content.stream == Some(stream))
            .map(|(call, _)| *call)
    }

    /// A content is here, or as much of it as is shown.
    pub fn finish(&mut self, call: u64, bytes: &[u8]) -> Option<Reply> {
        let content = self.contents.remove(&call)?;
        let text = String::from_utf8_lossy(bytes.get(..TEXT_LIMIT).unwrap_or(bytes)).into_owned();
        let result = if content.is_error {
            Err(CoreFailure {
                code: String::new(),
                message: text,
            })
        } else {
            Ok(CoreReply::Text(text))
        };
        Some((call, result))
    }

    pub fn cancel_content(call: u64) -> DesktopLinkClientMessage {
        DesktopLinkClientMessage::SchemeCancel(DesktopLinkClientMessageSchemeCancel { id: call })
    }
}

fn request_of(call: u64, exchange: &Exchange) -> Outgoing {
    match exchange.request() {
        CoreRequest::Route {
            route,
            params,
            query,
            body,
            idempotency_key,
        } => {
            let request = DesktopClientMessageCallRequest {
                params,
                query,
                body,
                base_revision: None,
                idempotency_key: idempotency_key.map(Into::into),
                device: None,
            };
            let message = DesktopClientMessageCall {
                id: call,
                route: route.as_str().into(),
                request,
            };
            Outgoing::Text(DesktopClientMessage::Call(message).to_json_text())
        }
        CoreRequest::Content { path } => {
            let url = format!("fdash://app/api/v1/fs/content?path={}", query_text(&path));
            Outgoing::Message(DesktopLinkClientMessage::SchemeRequest(
                DesktopLinkClientMessageSchemeRequest {
                    id: call,
                    method: "GET".into(),
                    url: url.into(),
                    headers: Vec::new(),
                    body: None,
                },
            ))
        }
    }
}

/// Percent-encodes a value of a URL's query.
fn query_text(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            text.push(char::from(byte));
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }
    text
}
