//! Offers over the helper's link: the test plays the app and the program that pastes. No clipboard is opened.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "the helpers of a test fail loudly"
)]

use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use fdash_clipboard::{Clipboard, ServeError, serve};
use fdash_contracts::{LinkFrameDecoder, LinkFrameEncoder, LinkFrameEvent, LinkFrameKind};
use fdash_os::clipboard::{
    ClipboardError, ClipboardFiles, ClipboardLimits, OfferSource, Unavailable, Units,
};

/// Gives each source it is offered to the test.
struct Taking(Sender<Arc<dyn OfferSource>>);

impl Clipboard for Taking {
    fn write(&mut self, _: bool, _: &[u16], _: &[Units]) -> Result<(), ClipboardError> {
        Ok(())
    }

    fn read(&mut self, _: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError> {
        Ok(ClipboardFiles::default())
    }

    fn clear(&mut self, _: u32) -> Result<bool, ClipboardError> {
        Ok(false)
    }

    fn offer(&mut self, _: &[u16], source: Arc<dyn OfferSource>) -> Result<(), ClipboardError> {
        self.0.send(source).unwrap();
        Ok(())
    }

    fn close(&mut self) {}
}

struct FromApp(Receiver<Vec<u8>>, Vec<u8>);

impl Read for FromApp {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.1.is_empty() {
            self.1 = self.0.recv().unwrap_or_default();
        }
        let count = into.len().min(self.1.len());
        into[..count].copy_from_slice(&self.1[..count]);
        self.1.drain(..count);
        Ok(count)
    }
}

struct ToApp(Sender<Vec<u8>>);

impl Write for ToApp {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _gone = self.0.send(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What the helper wrote: a message as its text, a credit as `credit <stream> <bytes>`.
struct App {
    frames: LinkFrameEncoder,
    to_helper: Sender<Vec<u8>>,
    from_helper: Receiver<Vec<u8>>,
    decoder: LinkFrameDecoder,
    heard: Vec<String>,
    message: Vec<u8>,
    serving: JoinHandle<Result<(), ServeError>>,
    offered: Receiver<Arc<dyn OfferSource>>,
}

impl App {
    fn start() -> Self {
        let (to_helper, input) = channel();
        let (output, from_helper) = channel();
        let (taken, offered) = channel();
        let serving = std::thread::spawn(move || {
            serve(
                FromApp(input, Vec::new()),
                ToApp(output),
                &mut Taking(taken),
            )
        });
        Self {
            frames: LinkFrameEncoder::default(),
            to_helper,
            from_helper,
            decoder: LinkFrameDecoder::default(),
            heard: Vec::new(),
            message: Vec::new(),
            serving,
            offered,
        }
    }

    fn frame(&mut self, kind: LinkFrameKind, stream: u32, payload: &[u8]) {
        let header = self.frames.header(kind, stream, payload.len()).unwrap();
        let mut bytes = header.to_vec();
        bytes.extend_from_slice(payload);
        self.to_helper.send(bytes).unwrap();
    }

    fn say(&mut self, message: &str) {
        self.frame(LinkFrameKind::Message, 0, message.as_bytes());
    }

    fn hear(&mut self) -> String {
        while self.heard.is_empty() {
            let bytes = self.from_helper.recv_timeout(Duration::from_secs(20));
            let bytes = bytes.expect("the helper says something");
            let mut chunk = bytes.as_slice();
            while let Some(event) = self.decoder.next(&mut chunk) {
                match event {
                    LinkFrameEvent::Message { bytes, last } => {
                        self.message.extend_from_slice(bytes);
                        if last {
                            let text = std::mem::take(&mut self.message);
                            self.heard.push(String::from_utf8(text).unwrap());
                        }
                    }
                    LinkFrameEvent::Credit { stream, bytes } => {
                        self.heard.push(format!("credit {stream} {bytes}"));
                    }
                    other => panic!("not said by the helper: {other:?}"),
                }
            }
        }
        self.heard.remove(0)
    }

    fn offer(&mut self) -> Arc<dyn OfferSource> {
        self.say(r#"{"type":"clipboard.offer","id":7,"record":"{}"}"#);
        assert_eq!(self.hear(), r#"{"type":"clipboard.written","id":7}"#);
        self.offered.recv().unwrap()
    }
}

/// Runs what a pasting program does on a thread of its own, as it waits for the app.
fn pasting<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> JoinHandle<T> {
    std::thread::spawn(work)
}

fn asked(source: &Arc<dyn OfferSource>) -> JoinHandle<Result<usize, Unavailable>> {
    let source = Arc::clone(source);
    pasting(move || source.list(&mut || {}).map(|items| items.len()))
}

#[test]
fn asks_the_app_for_the_list_and_the_bytes_and_says_when_nobody_needs_them() {
    let mut app = App::start();
    let source = app.offer();
    let listing = {
        let source = Arc::clone(&source);
        pasting(move || source.list(&mut || {}).unwrap())
    };
    assert_eq!(
        app.hear(),
        r#"{"type":"clipboard.list","offer":7,"request":1}"#
    );
    app.say(concat!(
        r#"{"type":"clipboard.listed","request":1,"items":[{"segments":["d"],"folder":true},"#,
        r#"{"segments":["d","f"],"folder":false,"size":5,"modified":1}]}"#,
    ));
    let items = listing.join().unwrap();
    assert_eq!(items[1].name, "d\\f".encode_utf16().collect::<Vec<_>>());

    let mut content = source.open(1, 2).unwrap();
    assert_eq!(
        app.hear(),
        r#"{"type":"clipboard.open","offer":7,"request":2,"item":1,"from":2}"#
    );
    app.frame(LinkFrameKind::Data, 2, b"llo");
    app.frame(LinkFrameKind::End, 2, b"");
    let reading = pasting(move || {
        let mut all = Vec::new();
        let mut buffer = [0; 2];
        loop {
            let read = content.read(&mut buffer, &mut || {}).unwrap();
            if read == 0 {
                return all;
            }
            all.extend_from_slice(&buffer[..read]);
        }
    });
    assert_eq!(reading.join().unwrap(), b"llo");
    drop(source);
    assert_eq!(app.hear(), r#"{"type":"clipboard.released","offer":7}"#);
}

#[test]
fn fails_a_list_that_is_refused_or_has_an_unsafe_name() {
    let mut app = App::start();
    let source = app.offer();
    let listing = asked(&source);
    app.hear();
    app.say(r#"{"type":"clipboard.refused","request":1}"#);
    assert_eq!(listing.join().unwrap(), Err(Unavailable));
    let listing = asked(&source);
    app.hear();
    app.say(concat!(
        r#"{"type":"clipboard.listed","request":2,"items":[{"segments":["a"],"folder":false},"#,
        r#"{"segments":["..","b"],"folder":false}]}"#,
    ));
    assert_eq!(listing.join().unwrap(), Err(Unavailable));
}

#[test]
fn grants_what_was_read_stops_what_is_read_no_more_and_fails_an_aborted_file() {
    let mut app = App::start();
    let source = app.offer();
    let mut content = source.open(0, 0).unwrap();
    app.hear();
    let part = vec![1; 256 * 1024];
    app.frame(LinkFrameKind::Data, 1, &part);
    app.frame(LinkFrameKind::Data, 1, &part);
    let mut buffer = vec![0; 1024 * 1024];
    let mut read = 0;
    while read < 2 * part.len() {
        read += content.read(&mut buffer, &mut || {}).unwrap();
    }
    assert_eq!(app.hear(), "credit 1 524288");
    drop(content);
    assert_eq!(app.hear(), r#"{"type":"clipboard.stop","request":1}"#);
    // What was under way is dropped.
    app.frame(LinkFrameKind::Data, 1, &part);

    let mut content = source.open(0, 0).unwrap();
    app.hear();
    app.frame(LinkFrameKind::Data, 2, b"a");
    app.frame(LinkFrameKind::Abort, 2, b"");
    assert_eq!(content.read(&mut buffer, &mut || {}), Ok(1));
    assert_eq!(content.read(&mut buffer, &mut || {}), Err(Unavailable));
}

#[test]
fn a_paste_that_waits_holds_up_no_question_and_fails_when_the_app_is_gone() {
    let mut app = App::start();
    let source = app.offer();
    let mut content = source.open(0, 0).unwrap();
    app.hear();
    let (waits, waiting) = channel();
    let reading = pasting(move || {
        content.read(&mut [0; 8], &mut || {
            let _told = waits.send(());
        })
    });
    waiting.recv().unwrap();
    app.say(r#"{"type":"clipboard.read","id":8}"#);
    assert!(
        app.hear()
            .starts_with(r#"{"type":"clipboard.content","id":8"#)
    );
    let App {
        to_helper, serving, ..
    } = app;
    drop(to_helper);
    assert_eq!(reading.join().unwrap(), Err(Unavailable));
    serving.join().unwrap().unwrap();
    assert!(source.list(&mut || {}).is_err());
}

#[test]
fn ends_the_link_when_more_comes_than_was_granted() {
    let mut app = App::start();
    let source = app.offer();
    let content = source.open(0, 0).unwrap();
    app.hear();
    for _ in 0..9 {
        app.frame(LinkFrameKind::Data, 1, &vec![0; 256 * 1024]);
    }
    let ended = app.serving.join().unwrap();
    assert!(matches!(ended, Err(ServeError::Protocol)), "{ended:?}");
    drop(content);
}
