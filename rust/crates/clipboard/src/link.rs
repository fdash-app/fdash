//! The helper's side of its link that is shared by its threads: what is written to the app, and the requests of
//! offers that wait for what the app sends.

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

use fdash_contracts::{
    ClipboardLinkAppMessageClipboardListedItemsItem as Listed, ClipboardLinkHelperMessage,
    LINK_WINDOW_BYTES, LinkFrameEncoder, LinkFrameKind, Wire as _,
};

/// What comes for one request.
#[derive(Debug)]
pub(crate) enum Event {
    Listed(Vec<Listed>),
    Data(Vec<u8>),
    End,
    Refused,
}

struct Output {
    to: Box<dyn Write + Send>,
    frames: LinkFrameEncoder,
}

#[derive(Debug)]
struct Request {
    events: Sender<Event>,
    /// Bytes of its stream that were not granted again yet.
    unread: u64,
}

#[derive(Debug, Default)]
struct Waiting {
    requests: HashMap<u32, Request>,
    last: u32,
    closed: bool,
}

pub(crate) struct Link {
    output: Mutex<Output>,
    waiting: Mutex<Waiting>,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Link").finish_non_exhaustive()
    }
}

/// What a lock guards is whole after every step, so a thread that failed leaves it usable.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Link {
    pub(crate) fn new(to: impl Write + Send + 'static) -> Self {
        Self {
            output: Mutex::new(Output {
                to: Box::new(to),
                frames: LinkFrameEncoder::default(),
            }),
            waiting: Mutex::default(),
        }
    }

    fn frame(
        &self,
        kind: LinkFrameKind,
        stream: u32,
        length: usize,
        payload: &[u8],
    ) -> io::Result<()> {
        let mut output = locked(&self.output);
        let header = output.frames.header(kind, stream, length);
        let header = header.map_err(io::Error::other)?;
        output.to.write_all(&header)?;
        output.to.write_all(payload)?;
        output.to.flush()
    }

    /// Fails for a message that is too long for a frame, without writing anything.
    pub(crate) fn send(&self, message: &ClipboardLinkHelperMessage) -> io::Result<()> {
        let text = message.to_json_text();
        self.frame(LinkFrameKind::Message, 0, text.len(), text.as_bytes())
    }

    pub(crate) fn send_close(&self) -> io::Result<()> {
        self.frame(LinkFrameKind::Close, 0, 0, &[])
    }

    /// The app may send as many bytes more of the stream of `request`.
    pub(crate) fn grant(&self, request: u32, bytes: u32) -> io::Result<()> {
        if let Some(waiting) = locked(&self.waiting).requests.get_mut(&request) {
            waiting.unread = waiting.unread.saturating_sub(u64::from(bytes));
        }
        self.frame(LinkFrameKind::Credit, request, bytes as usize, &[])
    }

    /// A new request and what will come for it; `None` when the link has ended.
    pub(crate) fn request(&self) -> Option<(u32, Receiver<Event>)> {
        let mut waiting = locked(&self.waiting);
        if waiting.closed {
            return None;
        }
        // Numbers are not used twice within one run of the helper.
        waiting.last = waiting.last.checked_add(1)?;
        let number = waiting.last;
        let (events, received) = channel();
        waiting
            .requests
            .insert(number, Request { events, unread: 0 });
        Some((number, received))
    }

    pub(crate) fn forget(&self, request: u32) {
        locked(&self.waiting).requests.remove(&request);
    }

    /// Hands on what came; what no request waits for is dropped. `false`: more bytes than were granted.
    pub(crate) fn deliver(&self, request: u32, event: Event) -> bool {
        let mut waiting = locked(&self.waiting);
        let Some(waiting) = waiting.requests.get_mut(&request) else {
            return true;
        };
        if let Event::Data(bytes) = &event {
            waiting.unread += bytes.len() as u64;
            if waiting.unread > LINK_WINDOW_BYTES {
                return false;
            }
        }
        let _gone = waiting.events.send(event);
        true
    }

    /// Nothing more comes: whoever waits fails.
    pub(crate) fn close(&self) {
        let mut waiting = locked(&self.waiting);
        waiting.closed = true;
        waiting.requests.clear();
    }
}
