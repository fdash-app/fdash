//! Writing the link: messages and streams as frames, a stream only as far as the core lets it.

use std::collections::HashMap;
use std::io::Write;

use fdash_contracts::{
    DesktopLinkClientMessage, LINK_STREAM_WINDOW_BYTES, LinkFrameEncoder, LinkFrameKind,
    MAX_LINK_DATA_BYTES, Wire as _, next_stream_id,
};

/// The bytes of a stream that the core has not taken yet.
#[derive(Debug)]
struct Outgoing {
    bytes: Vec<u8>,
    sent: usize,
    /// How far it may be sent.
    granted: usize,
}

#[derive(Debug)]
pub(crate) struct FrameWriter<W> {
    output: W,
    encoder: LinkFrameEncoder,
    last_stream: u32,
    streams: HashMap<u32, Outgoing>,
}

impl<W: Write> FrameWriter<W> {
    pub fn new(output: W) -> Self {
        Self {
            output,
            encoder: LinkFrameEncoder::default(),
            last_stream: 0,
            streams: HashMap::new(),
        }
    }

    pub fn message(&mut self, message: &DesktopLinkClientMessage) -> Result<(), String> {
        self.frame(LinkFrameKind::Message, 0, message.to_json_text().as_bytes())
    }

    /// Lets the core send `bytes` more of a stream.
    pub fn credit(&mut self, stream: u32, bytes: usize) -> Result<(), String> {
        self.header(LinkFrameKind::Credit, stream, bytes)?;
        self.flush()
    }

    /// Opens a stream with everything it will carry. The message that names it comes before its first bytes.
    pub fn stream(
        &mut self,
        bytes: Vec<u8>,
        announce: impl FnOnce(u32) -> DesktopLinkClientMessage,
    ) -> Result<(), String> {
        let stream = next_stream_id(self.last_stream);
        self.last_stream = stream;
        self.message(&announce(stream))?;
        let granted = usize::try_from(LINK_STREAM_WINDOW_BYTES).unwrap_or(usize::MAX);
        let outgoing = Outgoing {
            bytes,
            sent: 0,
            granted,
        };
        self.streams.insert(stream, outgoing);
        self.send_on(stream)
    }

    /// The core took `bytes` of a stream.
    pub fn granted(&mut self, stream: u32, bytes: usize) -> Result<(), String> {
        if let Some(outgoing) = self.streams.get_mut(&stream) {
            outgoing.granted = outgoing.granted.saturating_add(bytes);
        }
        self.send_on(stream)
    }

    /// The core does not want the rest of a stream.
    pub fn cancelled(&mut self, stream: u32) -> Result<(), String> {
        match self.streams.remove(&stream) {
            Some(_) => self.frame(LinkFrameKind::End, stream, &[]),
            None => Ok(()),
        }
    }

    fn send_on(&mut self, stream: u32) -> Result<(), String> {
        let Some(mut outgoing) = self.streams.remove(&stream) else {
            return Ok(());
        };
        let most = usize::try_from(MAX_LINK_DATA_BYTES).unwrap_or(usize::MAX);
        let end = outgoing.bytes.len().min(outgoing.granted);
        while outgoing.sent < end {
            let to = end.min(outgoing.sent.saturating_add(most));
            let part = outgoing.bytes.get(outgoing.sent..to).unwrap_or_default();
            self.frame(LinkFrameKind::Data, stream, part)?;
            outgoing.sent = to;
        }
        if outgoing.sent == outgoing.bytes.len() {
            return self.frame(LinkFrameKind::End, stream, &[]);
        }
        self.streams.insert(stream, outgoing);
        Ok(())
    }

    fn frame(&mut self, kind: LinkFrameKind, stream: u32, bytes: &[u8]) -> Result<(), String> {
        self.header(kind, stream, bytes.len())?;
        self.output.write_all(bytes).map_err(text)?;
        self.flush()
    }

    fn header(&mut self, kind: LinkFrameKind, stream: u32, length: usize) -> Result<(), String> {
        let header = self.encoder.header(kind, stream, length)?;
        self.output.write_all(&header).map_err(text)
    }

    fn flush(&mut self) -> Result<(), String> {
        self.output.flush().map_err(text)
    }
}

#[expect(clippy::needless_pass_by_value, reason = "for map_err")]
fn text(error: std::io::Error) -> String {
    error.to_string()
}
