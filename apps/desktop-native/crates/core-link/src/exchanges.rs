//! The calls under way: which exchange an answer belongs to, and the streams that carry content.

use std::collections::{HashMap, HashSet};

use fdash_app_model::text::ScanProgress;
use fdash_app_model::{ContentHead, CoreFailure, CoreReply, CoreRequest, Exchange};
use fdash_contracts::{
    DesktopClientMessage, DesktopClientMessageCall, DesktopClientMessageCallRequest,
    DesktopCoreMessageReplyOutcome, DesktopLinkClientMessage, DesktopLinkClientMessageSchemeCancel,
    DesktopLinkClientMessageSchemeRequest, DesktopLinkCoreMessageSchemeHead, Wire as _, WireText,
};

/// What to send for a call.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// A text of the window.
    Text(String),
    Message(DesktopLinkClientMessage),
}

/// Content while it comes.
#[derive(Debug)]
struct Content {
    call: u64,
    exchange: Exchange,
}

#[derive(Debug, Default)]
pub(crate) struct Exchanges {
    calls: HashMap<u64, Exchange>,
    /// By the stream that carries it.
    contents: HashMap<u32, Content>,
    /// Streams nobody waits for any more; some of their bytes may still be on the way.
    dropped: HashSet<u32>,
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

    /// The head of a content and the stream of its body; the reply at once when no body follows.
    pub fn head(&mut self, head: &DesktopLinkCoreMessageSchemeHead) -> Option<Reply> {
        let stream = head.body.and_then(|stream| u32::try_from(stream).ok());
        let Some(mut exchange) = self.calls.remove(&head.id) else {
            self.dropped.extend(stream);
            return None;
        };
        let text = |text: &WireText| text.to_string_lossy().into_owned();
        let headers = head.headers.iter();
        exchange.begin(ContentHead {
            status: u16::try_from(head.status).unwrap_or(500),
            headers: headers
                .map(|(name, value)| (text(name), text(value)))
                .collect(),
        });
        let call = head.id;
        let Some(stream) = stream else {
            return Some((call, exchange.end(true)));
        };
        self.contents.insert(stream, Content { call, exchange });
        None
    }

    /// Whether the bytes of a stream are content; those nobody waits for are too.
    pub fn is_content(&self, stream: u32) -> bool {
        self.contents.contains_key(&stream) || self.dropped.contains(&stream)
    }

    /// Takes a part of a content; how far its scan is when it tells so.
    pub fn take(&mut self, stream: u32, bytes: &[u8]) -> Option<(u64, ScanProgress)> {
        let content = self.contents.get_mut(&stream)?;
        Some((content.call, content.exchange.take(bytes)?))
    }

    pub fn finish(&mut self, stream: u32, is_whole: bool) -> Option<Reply> {
        self.dropped.remove(&stream);
        let Content { call, exchange } = self.contents.remove(&stream)?;
        Some((call, exchange.end(is_whole)))
    }

    /// Nobody waits for a content any more.
    pub fn cancel(&mut self, call: u64) -> DesktopLinkClientMessage {
        self.calls.remove(&call);
        let mut contents = self.contents.iter();
        let stream = contents.find(|(_, content)| content.call == call);
        if let Some(stream) = stream.map(|(stream, _)| *stream) {
            self.contents.remove(&stream);
            self.dropped.insert(stream);
        }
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
            base_revision,
            idempotency_key,
        } => {
            let request = DesktopClientMessageCallRequest {
                params,
                query,
                body,
                base_revision,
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
        CoreRequest::Content { path, query, range } => {
            let mut url = format!("fdash://app/api/v1{path}");
            for (at, (name, value)) in query.iter().enumerate() {
                let sign = if at == 0 { '?' } else { '&' };
                url.push_str(&format!("{sign}{name}={}", query_text(value)));
            }
            let range = range.map(|(from, to)| {
                let last = to.saturating_sub(1);
                ("range".into(), format!("bytes={from}-{last}").into())
            });
            Outgoing::Message(DesktopLinkClientMessage::SchemeRequest(
                DesktopLinkClientMessageSchemeRequest {
                    id: call,
                    method: "GET".into(),
                    url: url.into(),
                    headers: range.into_iter().collect(),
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
