//! What an offer gives when somebody pastes it: asked from the app over the link, then handed on.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use fdash_contracts::{
    ClipboardLinkHelperMessage as Message, ClipboardLinkHelperMessageClipboardList,
    ClipboardLinkHelperMessageClipboardOpen, ClipboardLinkHelperMessageClipboardReleased,
    ClipboardLinkHelperMessageClipboardStop, LINK_CREDIT_STEP_BYTES,
};
use fdash_os::clipboard::{OfferSource, OfferedContent, OfferedItem, Unavailable};

use crate::link::{Event, Link};
use crate::names::offered;

const SLICE: Duration = Duration::from_millis(10);
/// An app that sends nothing for this many slices, five minutes, has failed.
const SLICES: u32 = 30_000;

fn wait(events: &Receiver<Event>, idle: &mut dyn FnMut()) -> Result<Event, Unavailable> {
    for _ in 0..SLICES {
        match events.recv_timeout(SLICE) {
            Ok(event) => return Ok(event),
            Err(RecvTimeoutError::Timeout) => idle(),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Err(Unavailable)
}

/// The offer `offer` of the app. When the last holder lets it go, the app hears of it.
#[derive(Debug)]
pub(crate) struct LinkSource {
    pub(crate) link: Arc<Link>,
    pub(crate) offer: u64,
}

impl OfferSource for LinkSource {
    fn list(&self, idle: &mut dyn FnMut()) -> Result<Vec<OfferedItem>, Unavailable> {
        let (request, events) = self.link.request().ok_or(Unavailable)?;
        let asked = Message::ClipboardList(ClipboardLinkHelperMessageClipboardList {
            offer: self.offer,
            request: request.into(),
        });
        let listed = self.link.send(&asked).map_err(|_| Unavailable);
        let listed = listed.and_then(|()| wait(&events, idle));
        self.link.forget(request);
        match listed? {
            Event::Listed(items) => offered(&items),
            _ => Err(Unavailable),
        }
    }

    fn open(&self, item: usize, from: u64) -> Result<Box<dyn OfferedContent>, Unavailable> {
        let (request, events) = self.link.request().ok_or(Unavailable)?;
        let content = LinkContent {
            link: Arc::clone(&self.link),
            request,
            events,
            chunk: Vec::new(),
            at: 0,
            taken: 0,
            ended: false,
        };
        let asked = Message::ClipboardOpen(ClipboardLinkHelperMessageClipboardOpen {
            offer: self.offer,
            request: request.into(),
            item: item as u64,
            from,
        });
        self.link.send(&asked).map_err(|_| Unavailable)?;
        Ok(Box::new(content))
    }
}

impl Drop for LinkSource {
    fn drop(&mut self) {
        let released = Message::ClipboardReleased(ClipboardLinkHelperMessageClipboardReleased {
            offer: self.offer,
        });
        // A link that has ended has nobody to tell.
        let _sent = self.link.send(&released);
    }
}

/// The stream of one request.
#[derive(Debug)]
struct LinkContent {
    link: Arc<Link>,
    request: u32,
    events: Receiver<Event>,
    chunk: Vec<u8>,
    at: usize,
    /// Bytes read since the last grant.
    taken: u64,
    ended: bool,
}

impl OfferedContent for LinkContent {
    fn read(&mut self, buffer: &mut [u8], idle: &mut dyn FnMut()) -> Result<usize, Unavailable> {
        if self.at == self.chunk.len() {
            if self.ended {
                return Ok(0);
            }
            match wait(&self.events, idle)? {
                Event::Data(bytes) => (self.chunk, self.at) = (bytes, 0),
                Event::End => {
                    self.ended = true;
                    return Ok(0);
                }
                _ => return Err(Unavailable),
            }
        }
        let rest = self.chunk.get(self.at..).unwrap_or_default();
        let count = rest.len().min(buffer.len());
        let (Some(target), Some(bytes)) = (buffer.get_mut(..count), rest.get(..count)) else {
            return Err(Unavailable);
        };
        target.copy_from_slice(bytes);
        self.at += count;
        self.taken += count as u64;
        if self.taken >= LINK_CREDIT_STEP_BYTES {
            let taken = u32::try_from(self.taken).map_err(|_| Unavailable)?;
            self.link
                .grant(self.request, taken)
                .map_err(|_| Unavailable)?;
            self.taken = 0;
        }
        Ok(count)
    }
}

impl Drop for LinkContent {
    fn drop(&mut self) {
        self.link.forget(self.request);
        if !self.ended {
            let stop = Message::ClipboardStop(ClipboardLinkHelperMessageClipboardStop {
                request: self.request.into(),
            });
            let _sent = self.link.send(&stop);
        }
    }
}
