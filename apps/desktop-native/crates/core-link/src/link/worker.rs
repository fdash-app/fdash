//! The thread of the link: the frames both ways, the streams and the state of the events.

use std::collections::HashMap;
use std::io::Write;

use fdash_app_model::text::ScanProgress;
use fdash_app_model::{CoreCall, CoreFailure, Event, Exchange};
use fdash_contracts::{
    API_VERSION, Contract as _, DesktopClientMessage, DesktopClientMessageEventsOpen,
    DesktopClientMessageEventsSend, DesktopCoreMessage, DesktopLinkClientMessage,
    DesktopLinkClientMessageStreamCredit, DesktopLinkClientMessageWindowMessage,
    DesktopLinkClientMessageWindowOpen, DesktopLinkClientMessageWindowStream,
    DesktopLinkCoreMessage, Json, LINK_TEXT_MAX_LENGTH, LinkFrameDecoder, LinkFrameEvent,
    Wire as _, WireText, WsClientMessage, WsHello, WsServerMessage,
};

use crate::direct::{Direct, FileAnswer, FileRequest, RouteRequest};
use crate::exchanges::{Exchanges, Outgoing, Reply};
use crate::frames::FrameWriter;
use crate::texts::{Incoming, Texts};

const WINDOW: &str = "native";
const EVENTS: &str = "events";

/// What the thread of the link works on.
pub(super) enum Work {
    Call {
        call: u64,
        key: String,
        request: CoreCall,
    },
    /// Nobody waits for the answer to that call.
    Cancel(u64),
    Ask(
        RouteRequest,
        Box<dyn FnOnce(Result<Json, CoreFailure>) + Send>,
    ),
    Fetch(
        FileRequest,
        Box<dyn FnOnce(Result<FileAnswer, String>) + Send>,
    ),
    Received(Vec<u8>),
    /// The core's output ended.
    Ended,
    Close,
}

pub(super) struct Worker<F> {
    pub(super) writer: FrameWriter<Box<dyn Write + Send>>,
    decoder: LinkFrameDecoder,
    message: Vec<u8>,
    streams: HashMap<u32, Incoming>,
    texts: Texts,
    exchanges: Exchanges,
    direct: Direct,
    on_event: F,
}

/// What a frame means, without the borrow of its bytes.
enum Arrived {
    Message(DesktopLinkCoreMessage),
    Bytes {
        stream: u32,
        count: usize,
        progress: Option<(u64, ScanProgress)>,
    },
    End {
        stream: u32,
        is_whole: bool,
    },
    Nothing,
}

impl<F: FnMut(Event)> Worker<F> {
    pub(super) fn new(input: Box<dyn Write + Send>, on_event: F) -> Self {
        Self {
            writer: FrameWriter::new(input),
            decoder: LinkFrameDecoder::default(),
            message: Vec::new(),
            streams: HashMap::new(),
            texts: Texts::default(),
            exchanges: Exchanges::default(),
            direct: Direct::default(),
            on_event,
        }
    }

    pub(super) fn tell(&mut self, event: Event) {
        (self.on_event)(event);
    }

    /// An error ends the link; it says why, or nothing when the app closed it.
    pub(super) fn take(&mut self, work: Work) -> Result<(), String> {
        match work {
            Work::Call { call, key, request } => {
                let request = self.exchanges.begin(call, Exchange::new(request, key));
                self.send(request)
            }
            Work::Cancel(call) => {
                let message = self.exchanges.cancel(call);
                self.writer.message(&message)
            }
            Work::Ask(request, done) => {
                let text = self.direct.ask(request, done);
                self.say(text)
            }
            Work::Fetch(request, done) => {
                let message = self.direct.fetch(request, done);
                self.writer.message(&message)
            }
            Work::Received(bytes) => self.received(&bytes),
            Work::Ended => Err("The core has stopped.".to_owned()),
            Work::Close => {
                self.writer.message(&DesktopLinkClientMessage::Shutdown)?;
                Ok(())
            }
        }
    }

    fn send(&mut self, request: Outgoing) -> Result<(), String> {
        match request {
            Outgoing::Message(message) => self.writer.message(&message),
            Outgoing::Text(text) => self.say(text),
        }
    }

    /// Says something as the window; a long text goes as a stream.
    fn say(&mut self, text: String) -> Result<(), String> {
        let window_id = WireText::from(WINDOW);
        // Never more units than bytes.
        if text.len() as u64 > LINK_TEXT_MAX_LENGTH {
            return self.writer.stream(text.into_bytes(), |stream| {
                DesktopLinkClientMessage::WindowStream(DesktopLinkClientMessageWindowStream {
                    window_id,
                    stream: stream.into(),
                })
            });
        }
        let message = DesktopLinkClientMessageWindowMessage {
            window_id,
            text: text.into(),
        };
        self.writer
            .message(&DesktopLinkClientMessage::WindowMessage(message))
    }

    fn received(&mut self, mut bytes: &[u8]) -> Result<(), String> {
        while let Some(event) = self.decoder.next(&mut bytes) {
            let arrived = match event {
                LinkFrameEvent::Message { bytes, last } => {
                    self.message.extend_from_slice(bytes);
                    if last {
                        let message = std::mem::take(&mut self.message);
                        Arrived::Message(read_message(&message)?)
                    } else {
                        Arrived::Nothing
                    }
                }
                LinkFrameEvent::Data { stream, bytes } => {
                    let progress = if self.exchanges.is_content(stream) {
                        self.exchanges.take(stream, bytes)
                    } else {
                        let incoming = self.streams.entry(stream).or_default();
                        incoming.bytes.extend_from_slice(bytes);
                        None
                    };
                    Arrived::Bytes {
                        stream,
                        count: bytes.len(),
                        progress,
                    }
                }
                LinkFrameEvent::End { stream } => Arrived::End {
                    stream,
                    is_whole: true,
                },
                LinkFrameEvent::Abort { stream, .. } => Arrived::End {
                    stream,
                    is_whole: false,
                },
                LinkFrameEvent::Credit { .. } | LinkFrameEvent::Close => Arrived::Nothing,
                LinkFrameEvent::Invalid { reason } => return Err(reason),
            };
            self.arrived(arrived)?;
        }
        Ok(())
    }

    fn arrived(&mut self, arrived: Arrived) -> Result<(), String> {
        match arrived {
            Arrived::Nothing => Ok(()),
            Arrived::Bytes {
                stream,
                count,
                progress,
            } => {
                if let Some((call, progress)) = progress {
                    self.tell(Event::Progress { call, progress });
                }
                // Read as it comes: what arrived may be followed by as much.
                self.writer.credit(stream, count)?;
                let credit = DesktopLinkClientMessageStreamCredit {
                    stream: stream.into(),
                    bytes: count as u64,
                };
                self.writer
                    .message(&DesktopLinkClientMessage::StreamCredit(credit))
            }
            Arrived::End { stream, is_whole } => {
                if self.exchanges.is_content(stream) {
                    let reply = self.exchanges.finish(stream, is_whole);
                    reply.into_iter().for_each(|reply| self.replied(reply));
                    return Ok(());
                }
                if let Some(file) = self.direct.file_of(stream) {
                    let body = self.streams.remove(&stream).unwrap_or_default().bytes;
                    self.direct.finish(file, body, is_whole);
                    return Ok(());
                }
                let incoming = self.streams.entry(stream).or_default();
                incoming.has_ended = true;
                incoming.is_cut = !is_whole;
                self.read_texts()
            }
            Arrived::Message(message) => self.told(message),
        }
    }

    /// The first bytes of a content, or all of them, may have come before its head was read.
    fn catch_up(&mut self, stream: u32) {
        let Some(early) = self.streams.remove(&stream) else {
            return;
        };
        if let Some((call, progress)) = self.exchanges.take(stream, &early.bytes) {
            self.tell(Event::Progress { call, progress });
        }
        if early.has_ended
            && let Some(reply) = self.exchanges.finish(stream, !early.is_cut)
        {
            self.replied(reply);
        }
    }

    fn told(&mut self, message: DesktopLinkCoreMessage) -> Result<(), String> {
        match message {
            DesktopLinkCoreMessage::Ready(_) => self.open_window(),
            DesktopLinkCoreMessage::Failed(failed) => {
                Err(failed.message.to_string_lossy().into_owned())
            }
            DesktopLinkCoreMessage::WindowMessage(message) => {
                self.texts.push(message.text.to_string_lossy().into_owned());
                self.read_texts()
            }
            DesktopLinkCoreMessage::WindowStream(message) => {
                self.texts.push_stream(stream_id(message.stream));
                self.read_texts()
            }
            DesktopLinkCoreMessage::SchemeHead(head) => {
                let stream = head.body.map(stream_id);
                if !Direct::owns(head.id) {
                    let reply = self.exchanges.head(&head);
                    reply.into_iter().for_each(|reply| self.replied(reply));
                    stream.into_iter().for_each(|stream| self.catch_up(stream));
                    return Ok(());
                }
                self.direct.head(&head);
                // The whole file may have come before its head was read.
                let ended = |id: &u32| self.streams.get(id).is_some_and(|s| s.has_ended);
                if let Some(stream) = stream.filter(ended) {
                    let body = self.streams.remove(&stream).unwrap_or_default();
                    self.direct.finish(head.id, body.bytes, !body.is_cut);
                }
                Ok(())
            }
            DesktopLinkCoreMessage::StreamCredit(credit) => {
                let bytes = usize::try_from(credit.bytes).unwrap_or(usize::MAX);
                self.writer.granted(stream_id(credit.stream), bytes)
            }
            DesktopLinkCoreMessage::StreamCancel(cancel) => {
                self.writer.cancelled(stream_id(cancel.stream))
            }
        }
    }

    /// The core is ready: the app is its one window, and wants to hear the news.
    fn open_window(&mut self) -> Result<(), String> {
        let window = DesktopLinkClientMessageWindowOpen {
            window_id: WINDOW.into(),
        };
        self.writer
            .message(&DesktopLinkClientMessage::WindowOpen(window))?;
        let open = DesktopClientMessageEventsOpen { id: EVENTS.into() };
        self.say(DesktopClientMessage::EventsOpen(open).to_json_text())?;
        let hello = WsHello {
            api_version: API_VERSION.into(),
            last_seq: None,
            start_id: None,
        };
        let hello = DesktopClientMessageEventsSend {
            id: EVENTS.into(),
            text: WsClientMessage::Hello(hello).to_json_text().into(),
        };
        self.say(DesktopClientMessage::EventsSend(hello).to_json_text())
    }

    fn read_texts(&mut self) -> Result<(), String> {
        while let Some(text) = self.texts.next(&mut self.streams) {
            let message = DesktopCoreMessage::parse(parse_json(&text?)?);
            match message.map_err(|_| "The core sent an unknown message.".to_owned())? {
                DesktopCoreMessage::Reply(reply) if Direct::owns(reply.id) => {
                    self.direct.answered(reply.id, reply.outcome);
                }
                DesktopCoreMessage::Reply(reply) => {
                    match self.exchanges.answered(reply.id, reply.outcome) {
                        Some(Ok(reply)) => self.replied(reply),
                        Some(Err(next)) => self.send(next)?,
                        None => {}
                    }
                }
                DesktopCoreMessage::EventsMessage(message) => {
                    let json = parse_json(&message.text.to_string_lossy())?;
                    // News this app does not know are no reason to stop.
                    match WsServerMessage::parse(json) {
                        Ok(WsServerMessage::Welcome(_)) => self.tell(Event::Connected),
                        Ok(message) => self.tell(Event::Core(Box::new(message))),
                        Err(_) => {}
                    }
                }
                DesktopCoreMessage::EventsClosed(closed) => {
                    return Err(closed.reason.to_string_lossy().into_owned());
                }
            }
        }
        Ok(())
    }

    fn replied(&mut self, (call, result): Reply) {
        self.tell(Event::Reply { call, result });
    }
}

fn stream_id(id: u64) -> u32 {
    u32::try_from(id).unwrap_or_default()
}

fn parse_json(text: &str) -> Result<Json, String> {
    Json::parse(text).map_err(|error| error.to_string())
}

fn read_message(bytes: &[u8]) -> Result<DesktopLinkCoreMessage, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    let message = DesktopLinkCoreMessage::parse(parse_json(text)?);
    message.map_err(|_| "The core sent an unknown message.".to_owned())
}
