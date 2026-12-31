//! The helper's end of its link (ADR-0014): frames over two pipes, until the app closes it. One thread reads
//! and hands what belongs to an offer to whoever waits for it; the questions of the app are answered in order on
//! the other, so that a paste that waits for bytes never holds up a new copy.

use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use fdash_contracts::{ClipboardLinkAppMessage, Contract as _, LinkFrameDecoder, LinkFrameEvent};
use fdash_json::Json;
use fdash_os::clipboard::ClipboardError;

use crate::Clipboard;
use crate::answer::{answer, failed};
use crate::link::{Event, Link};

#[derive(Debug)]
pub enum ServeError {
    Pipe(io::Error),
    /// The app sent what is no message of this link; nothing more is read.
    Protocol,
}

impl From<io::Error> for ServeError {
    fn from(error: io::Error) -> Self {
        Self::Pipe(error)
    }
}

/// What the reading thread tells the other.
enum Heard {
    Question(ClipboardLinkAppMessage),
    /// How the link ended; `true`: closed by the app, which waits for the same.
    Ended(Result<bool, ServeError>),
}

/// Answers until the app closes the link or the input ends.
pub fn serve(
    input: impl Read + Send + 'static,
    output: impl Write + Send + 'static,
    clipboard: &mut impl Clipboard,
) -> Result<(), ServeError> {
    let link = Arc::new(Link::new(output));
    let (tell, heard) = channel();
    let reading = Arc::clone(&link);
    // It ends with the input; the process does not wait for it.
    std::thread::Builder::new()
        .name("link".into())
        .spawn(move || {
            let ended = read(input, &reading, &tell);
            reading.close();
            let _gone = tell.send(Heard::Ended(ended));
        })?;
    let ended = loop {
        match heard.recv() {
            Ok(Heard::Question(asked)) => {
                if let Err(error) = reply(asked, &link, clipboard) {
                    break Err(ServeError::Pipe(error));
                }
            }
            Ok(Heard::Ended(ended)) => break ended,
            Err(_) => break Err(ServeError::Protocol),
        }
    };
    link.close();
    clipboard.close();
    if ended? {
        link.send_close()?;
    }
    Ok(())
}

fn read(mut input: impl Read, link: &Link, tell: &Sender<Heard>) -> Result<bool, ServeError> {
    let mut decoder = LinkFrameDecoder::default();
    let mut message = Vec::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = match input.read(&mut buffer) {
            Ok(0) => return Ok(false),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        let mut chunk = buffer.get(..read).unwrap_or_default();
        while let Some(event) = decoder.next(&mut chunk) {
            let delivered = match event {
                LinkFrameEvent::Message { bytes, last } => {
                    message.extend_from_slice(bytes);
                    if last {
                        hear(parse(&message)?, link, tell);
                        message = Vec::new();
                    }
                    true
                }
                LinkFrameEvent::Data { stream, bytes } => {
                    link.deliver(stream, Event::Data(bytes.to_vec()))
                }
                LinkFrameEvent::End { stream } => link.deliver(stream, Event::End),
                LinkFrameEvent::Abort { stream, .. } => link.deliver(stream, Event::Refused),
                LinkFrameEvent::Close => return Ok(true),
                // The helper sends no stream that could be granted.
                _ => false,
            };
            if !delivered {
                return Err(ServeError::Protocol);
            }
        }
    }
}

fn hear(message: ClipboardLinkAppMessage, link: &Link, tell: &Sender<Heard>) {
    use ClipboardLinkAppMessage as Message;
    let request = |number: u64| u32::try_from(number).unwrap_or_default();
    match message {
        Message::ClipboardListed(listed) => {
            link.deliver(request(listed.request), Event::Listed(listed.items));
        }
        Message::ClipboardRefused(refused) => {
            link.deliver(request(refused.request), Event::Refused);
        }
        // The other thread is gone only when everything ends.
        question => drop(tell.send(Heard::Question(question))),
    }
}

fn parse(bytes: &[u8]) -> Result<ClipboardLinkAppMessage, ServeError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ServeError::Protocol)?;
    let json = Json::parse(text).map_err(|_| ServeError::Protocol)?;
    ClipboardLinkAppMessage::parse(json).map_err(|_| ServeError::Protocol)
}

/// Writes one answer; one that is too long for a frame is replaced by saying so.
fn reply(
    asked: ClipboardLinkAppMessage,
    link: &Arc<Link>,
    clipboard: &mut impl Clipboard,
) -> io::Result<()> {
    let Some((id, message)) = answer(asked, link, clipboard) else {
        return Ok(());
    };
    link.send(&message)
        .or_else(|_| link.send(&failed(id, ClipboardError::TooLarge)))
}
