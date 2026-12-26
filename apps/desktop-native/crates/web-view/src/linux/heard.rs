//! What the engine tells the app.

use std::os::fd::OwnedFd;
use std::sync::mpsc;

use fdash_web_engine::{FromEngine, Memory, Sender, ToEngine};

use super::{Responder, below, tell};
use crate::{Leaving, Picture, Place, Request, WebViewEvent};

/// Reads what the engine tells and turns it into events; the pictures it copies out of the shared memory.
pub struct Pictures {
    pub memory: Option<(Memory, [usize; 4])>,
    pub drawer: Option<mpsc::Sender<below::Act>>,
    pub sender: Sender,
}

impl Pictures {
    pub fn heard(
        &mut self,
        message: FromEngine,
        beside: Option<OwnedFd>,
        on_event: &impl Fn(WebViewEvent),
    ) {
        on_event(match message {
            FromEngine::Ready(_) => WebViewEvent::Ready,
            FromEngine::Request(request) => WebViewEvent::Requested(
                Request {
                    method: request.method,
                    url: request.url,
                    headers: request.headers,
                },
                Responder {
                    id: request.id,
                    sender: self.sender.clone(),
                    is_answered: false,
                },
            ),
            FromEngine::Refused(url) => WebViewEvent::Refused(url),
            FromEngine::Loaded(None) => WebViewEvent::Loaded(Ok(())),
            FromEngine::Loaded(Some(error)) => WebViewEvent::Failed(error),
            FromEngine::Message(json) => WebViewEvent::Message(json),
            FromEngine::Cursor(name) => WebViewEvent::Cursor(name),
            FromEngine::Crashed(why) => WebViewEvent::Crashed(why),
            FromEngine::Leaves(is_forwards) => WebViewEvent::FocusLeaves(if is_forwards {
                Leaving::Forwards
            } else {
                Leaving::Backwards
            }),
            FromEngine::Typing(caret) => WebViewEvent::Typing(caret.map(|caret| {
                let [x, y, width, height] = caret.map(|n| i32::try_from(n).unwrap_or(0));
                Place {
                    x,
                    y,
                    width,
                    height,
                }
            })),
            FromEngine::Memory(sizes) => return self.remember(sizes, beside),
            FromEngine::Picture((slot, damage)) => {
                if let Some(drawer) = &self.drawer {
                    let _ = drawer.send(below::Act::Picture(slot, damage));
                    return;
                }
                let picture = self.copy(slot);
                let _ = tell(&self.sender, &ToEngine::Free(slot));
                match picture {
                    Some(picture) => WebViewEvent::Picture(picture),
                    None => return,
                }
            }
        });
    }

    fn remember(&mut self, sizes: (u32, u32, u32, u32), fd: Option<OwnedFd>) {
        let Some(fd) = fd else { return };
        if let Some(drawer) = &self.drawer {
            let _ = drawer.send(below::Act::Memory(sizes, fd));
            return;
        }
        let sizes = [sizes.0, sizes.1, sizes.2, sizes.3].map(|n| n as usize);
        let [width, height, stride, parts] = sizes;
        let length = stride
            .checked_mul(height)
            .and_then(|size| size.checked_mul(parts));
        let is_wide_enough = width
            .checked_mul(4)
            .is_some_and(|row| row > 0 && row <= stride);
        self.memory = length
            .filter(|_| is_wide_enough)
            .and_then(|length| Memory::of(fd, length).ok())
            .map(|memory| (memory, sizes));
    }

    /// A picture without what lies between its rows.
    fn copy(&self, slot: u32) -> Option<Picture> {
        let (memory, [width, height, stride, _]) = self.memory.as_ref()?;
        let size = stride * height;
        let start = (slot as usize).checked_mul(size)?;
        let part = memory.bytes().get(start..start.checked_add(size)?)?;
        let row = width * 4;
        let bytes = if row == *stride {
            part.to_vec()
        } else {
            part.chunks_exact(*stride)
                .flat_map(|line| line.get(..row).unwrap_or_default())
                .copied()
                .collect()
        };
        Some(Picture {
            width: u32::try_from(*width).ok()?,
            height: u32::try_from(*height).ok()?,
            bytes,
        })
    }
}
