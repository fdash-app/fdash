//! The helper's link and answers, over a clipboard that stands for the system's: no test here touches that one.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "the helpers of a test fail loudly"
)]

use std::io::{self, Cursor, Write};
use std::sync::{Arc, Mutex};

use fdash_clipboard::{Clipboard, ServeError, serve};
use fdash_contracts::{LinkFrameDecoder, LinkFrameEncoder, LinkFrameEvent, LinkFrameKind};
use fdash_os::clipboard::{ClipboardError, ClipboardFiles, ClipboardLimits, OfferSource, Units};

#[derive(Debug, Default)]
struct Fake {
    held: ClipboardFiles,
    refuses: Option<ClipboardError>,
}

impl Fake {
    fn check(&self) -> Result<(), ClipboardError> {
        self.refuses.map_or(Ok(()), Err)
    }
}

impl Clipboard for Fake {
    fn write(&mut self, cut: bool, record: &[u16], paths: &[Units]) -> Result<(), ClipboardError> {
        self.check()?;
        self.held = ClipboardFiles {
            cut,
            paths: paths.to_vec(),
            record: Some(record.to_vec()),
            token: self.held.token + 1,
        };
        Ok(())
    }

    fn read(&mut self, _: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError> {
        self.check()?;
        Ok(self.held.clone())
    }

    fn clear(&mut self, token: u32) -> Result<bool, ClipboardError> {
        self.check()?;
        let same = token == self.held.token;
        if same {
            self.held = ClipboardFiles {
                token: token + 1,
                ..ClipboardFiles::default()
            };
        }
        Ok(same)
    }

    fn offer(&mut self, _: &[u16], _: Arc<dyn OfferSource>) -> Result<(), ClipboardError> {
        self.check()
    }

    fn close(&mut self) {}
}

#[derive(Debug, Clone, Default)]
struct Output(Arc<Mutex<Vec<u8>>>);

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn frames(messages: &[&str], close: bool) -> Vec<u8> {
    let mut encoder = LinkFrameEncoder::default();
    let mut bytes = Vec::new();
    for message in messages {
        let header = encoder.header(LinkFrameKind::Message, 0, message.len());
        bytes.extend_from_slice(&header.unwrap());
        bytes.extend_from_slice(message.as_bytes());
    }
    if close {
        bytes.extend_from_slice(&encoder.header(LinkFrameKind::Close, 0, 0).unwrap());
    }
    bytes
}

/// The answers, and whether the last frame closed the link.
fn answers(bytes: &[u8]) -> (Vec<String>, bool) {
    let mut decoder = LinkFrameDecoder::default();
    let mut chunk = bytes;
    let (mut found, mut closed) = (Vec::new(), false);
    while let Some(event) = decoder.next(&mut chunk) {
        match event {
            LinkFrameEvent::Message { bytes, last: true } => {
                found.push(String::from_utf8(bytes.to_vec()).unwrap());
            }
            LinkFrameEvent::Close => closed = true,
            other => panic!("no message but {other:?}"),
        }
    }
    (found, closed)
}

fn run(input: Vec<u8>, clipboard: &mut Fake) -> (Result<(), ServeError>, Vec<u8>) {
    let output = Output::default();
    let ended = serve(Cursor::new(input), output.clone(), clipboard);
    let output = output.0.lock().unwrap().clone();
    (ended, output)
}

const READ: &str = r#"{"type":"clipboard.read","id":2}"#;

#[test]
fn writes_reads_and_clears_only_the_same_state() {
    // Half a pair of a name of Windows passes through as it is.
    let write = r#"{"type":"clipboard.write","id":1,"mode":"cut","record":"{}","paths":["C:\\a","C:\\\ud800"]}"#;
    let stale = r#"{"type":"clipboard.clear","id":3,"token":0}"#;
    let clear = r#"{"type":"clipboard.clear","id":4,"token":1}"#;
    let mut fake = Fake::default();
    let (ended, output) = run(frames(&[write, READ, stale, clear, READ], true), &mut fake);
    ended.unwrap();
    let (found, closed) = answers(&output);
    assert!(closed);
    assert_eq!(
        found,
        [
            r#"{"type":"clipboard.written","id":1}"#,
            r#"{"type":"clipboard.content","id":2,"token":1,"mode":"cut","paths":["C:\\a","C:\\\ud800"],"record":"{}"}"#,
            r#"{"type":"clipboard.cleared","id":3,"cleared":false}"#,
            r#"{"type":"clipboard.cleared","id":4,"cleared":true}"#,
            r#"{"type":"clipboard.content","id":2,"token":2,"mode":"copy","paths":[]}"#,
        ]
    );
}

#[test]
fn says_why_it_did_not_and_goes_on() {
    for (error, reason) in [
        (ClipboardError::Busy, "busy"),
        (ClipboardError::TooLarge, "tooLarge"),
        (ClipboardError::Failed, "failed"),
    ] {
        let mut fake = Fake {
            refuses: Some(error),
            ..Fake::default()
        };
        let (ended, output) = run(frames(&[READ, READ], false), &mut fake);
        ended.unwrap();
        let failed = format!(r#"{{"type":"clipboard.failed","id":2,"reason":"{reason}"}}"#);
        assert_eq!(answers(&output).0, [failed.clone(), failed]);
    }
}

#[test]
fn does_not_give_out_a_name_longer_than_any_name() {
    let held = ClipboardFiles {
        paths: vec![vec![0x61; 40_000]],
        ..ClipboardFiles::default()
    };
    let mut fake = Fake {
        held,
        refuses: None,
    };
    let (_, output) = run(frames(&[READ], false), &mut fake);
    assert!(answers(&output).0[0].contains("tooLarge"));
}

#[test]
fn reads_nothing_more_after_what_is_no_message() {
    let unknown = r#"{"type":"clipboard.format","id":1}"#;
    for input in [frames(&[unknown, READ], false), b"printed".to_vec()] {
        let (ended, output) = run(input, &mut Fake::default());
        assert!(matches!(ended, Err(ServeError::Protocol)), "{ended:?}");
        assert_eq!(output, [0_u8; 0]);
    }
}
