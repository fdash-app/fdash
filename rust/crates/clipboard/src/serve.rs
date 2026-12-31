//! The helper's end of its link (ADR-0014): messages in frames over two pipes, until the app closes it.

use std::io::{self, Read, Write};

use fdash_contracts::{
    ClipboardLinkAppMessage, ClipboardLinkHelperMessage, Contract as _, LinkFrameDecoder,
    LinkFrameEncoder, LinkFrameEvent, LinkFrameKind, Wire as _,
};
use fdash_json::Json;
use fdash_os::clipboard::ClipboardError;

use crate::Clipboard;
use crate::answer::{answer, failed};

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

/// Answers until the app closes the link or the input ends.
pub fn serve(
    mut input: impl Read,
    mut output: impl Write,
    clipboard: &mut impl Clipboard,
) -> Result<(), ServeError> {
    let mut decoder = LinkFrameDecoder::default();
    let mut encoder = LinkFrameEncoder::default();
    let mut message = Vec::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = match input.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        let mut chunk = buffer.get(..read).unwrap_or_default();
        while let Some(event) = decoder.next(&mut chunk) {
            match event {
                LinkFrameEvent::Message { bytes, last } => {
                    message.extend_from_slice(bytes);
                    if last {
                        let asked = parse(&message)?;
                        message = Vec::new();
                        let id = id_of(&asked);
                        send(&mut output, &mut encoder, &answer(asked, clipboard), id)?;
                    }
                }
                LinkFrameEvent::Close => {
                    let close = encoder.header(LinkFrameKind::Close, 0, 0);
                    output.write_all(&close.map_err(|_| ServeError::Protocol)?)?;
                    output.flush()?;
                    return Ok(());
                }
                // The link has no streams.
                _ => return Err(ServeError::Protocol),
            }
        }
    }
}

fn parse(bytes: &[u8]) -> Result<ClipboardLinkAppMessage, ServeError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ServeError::Protocol)?;
    let json = Json::parse(text).map_err(|_| ServeError::Protocol)?;
    ClipboardLinkAppMessage::parse(json).map_err(|_| ServeError::Protocol)
}

fn id_of(message: &ClipboardLinkAppMessage) -> u64 {
    match message {
        ClipboardLinkAppMessage::ClipboardWrite(message) => message.id,
        ClipboardLinkAppMessage::ClipboardRead(message) => message.id,
        ClipboardLinkAppMessage::ClipboardClear(message) => message.id,
    }
}

/// Writes one answer; one that is too long for a frame is replaced by saying so.
fn send(
    output: &mut impl Write,
    encoder: &mut LinkFrameEncoder,
    message: &ClipboardLinkHelperMessage,
    id: u64,
) -> Result<(), ServeError> {
    let mut text = message.to_json_text();
    let header = if let Ok(header) = encoder.header(LinkFrameKind::Message, 0, text.len()) {
        header
    } else {
        text = failed(id, ClipboardError::TooLarge).to_json_text();
        let again = encoder.header(LinkFrameKind::Message, 0, text.len());
        again.map_err(|_| ServeError::Protocol)?
    };
    output.write_all(&header)?;
    output.write_all(text.as_bytes())?;
    output.flush()?;
    Ok(())
}
