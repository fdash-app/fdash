//! The texts of the core for the window in their order. A long one comes as a stream, and those after it wait.

use std::collections::{HashMap, VecDeque};

#[derive(Debug)]
enum Text {
    Whole(String),
    Stream(u32),
}

/// A stream while its bytes come.
#[derive(Debug, Default)]
pub(crate) struct Incoming {
    pub bytes: Vec<u8>,
    pub has_ended: bool,
    /// It ended before its end.
    pub is_cut: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Texts {
    queue: VecDeque<Text>,
}

impl Texts {
    pub fn push(&mut self, text: String) {
        self.queue.push_back(Text::Whole(text));
    }

    pub fn push_stream(&mut self, stream: u32) {
        self.queue.push_back(Text::Stream(stream));
    }

    /// The next text when it is whole.
    pub fn next(&mut self, streams: &mut HashMap<u32, Incoming>) -> Option<Result<String, String>> {
        match self.queue.front()? {
            Text::Whole(_) => match self.queue.pop_front()? {
                Text::Whole(text) => Some(Ok(text)),
                Text::Stream(_) => None,
            },
            Text::Stream(stream) => {
                streams.get(stream).filter(|incoming| incoming.has_ended)?;
                let incoming = streams.remove(stream)?;
                self.queue.pop_front();
                Some(String::from_utf8(incoming.bytes).map_err(|error| error.to_string()))
            }
        }
    }
}
