//! What the helper answers to one question of the app.

use std::sync::Arc;

use fdash_contracts::{
    CLIPBOARD_RECORD_MAX_LENGTH, ClipboardLinkAppMessage,
    ClipboardLinkAppMessageClipboardWriteMode as WriteMode, ClipboardLinkHelperMessage as Answer,
    ClipboardLinkHelperMessageClipboardCleared, ClipboardLinkHelperMessageClipboardContent,
    ClipboardLinkHelperMessageClipboardContentMode as ContentMode,
    ClipboardLinkHelperMessageClipboardFailed,
    ClipboardLinkHelperMessageClipboardFailedReason as Reason,
    ClipboardLinkHelperMessageClipboardWritten, MAX_PLAN_SOURCES,
};
use fdash_json::WireText;
use fdash_os::clipboard::{ClipboardError, ClipboardFiles, ClipboardLimits, Units};

use crate::Clipboard;
use crate::link::Link;
use crate::offers::LinkSource;

/// The longest name Windows takes, in UTF-16 units.
const MOST_PATH_UNITS: usize = 32_767;

fn limits() -> ClipboardLimits {
    let most = |value: u64| usize::try_from(value).unwrap_or(usize::MAX);
    ClipboardLimits {
        paths: most(MAX_PLAN_SOURCES),
        record: most(CLIPBOARD_RECORD_MAX_LENGTH),
    }
}

fn units(text: &WireText) -> Units {
    text.units().collect()
}

pub(crate) fn failed(id: u64, error: ClipboardError) -> Answer {
    let reason = match error {
        ClipboardError::Busy => Reason::Busy,
        ClipboardError::TooLarge => Reason::TooLarge,
        ClipboardError::Failed => Reason::Failed,
    };
    Answer::ClipboardFailed(ClipboardLinkHelperMessageClipboardFailed { id, reason })
}

fn written(id: u64, result: Result<(), ClipboardError>) -> (u64, Answer) {
    let answer = match result {
        Ok(()) => Answer::ClipboardWritten(ClipboardLinkHelperMessageClipboardWritten { id }),
        Err(error) => failed(id, error),
    };
    (id, answer)
}

/// The answer to a question and its id; `None` for what is no question.
pub(crate) fn answer(
    message: ClipboardLinkAppMessage,
    link: &Arc<Link>,
    clipboard: &mut impl Clipboard,
) -> Option<(u64, Answer)> {
    Some(match message {
        ClipboardLinkAppMessage::ClipboardWrite(write) => {
            let paths: Vec<Units> = write.paths.iter().map(units).collect();
            let cut = write.mode == WriteMode::Cut;
            written(
                write.id,
                clipboard.write(cut, &units(&write.record), &paths),
            )
        }
        ClipboardLinkAppMessage::ClipboardOffer(offer) => {
            let source = Arc::new(LinkSource {
                link: Arc::clone(link),
                offer: offer.id,
            });
            written(offer.id, clipboard.offer(&units(&offer.record), source))
        }
        ClipboardLinkAppMessage::ClipboardRead(read) => match clipboard.read(limits()) {
            Ok(files) => (read.id, content(read.id, &files)),
            Err(error) => (read.id, failed(read.id, error)),
        },
        ClipboardLinkAppMessage::ClipboardClear(clear) => {
            let token = u32::try_from(clear.token).map_err(|_| ClipboardError::Failed);
            let answer = match token.and_then(|token| clipboard.clear(token)) {
                Ok(cleared) => {
                    Answer::ClipboardCleared(ClipboardLinkHelperMessageClipboardCleared {
                        id: clear.id,
                        cleared,
                    })
                }
                Err(error) => failed(clear.id, error),
            };
            (clear.id, answer)
        }
        // Taken by the thread that reads.
        ClipboardLinkAppMessage::ClipboardListed(_)
        | ClipboardLinkAppMessage::ClipboardRefused(_) => return None,
    })
}

fn content(id: u64, files: &ClipboardFiles) -> Answer {
    if files.paths.iter().any(|path| path.len() > MOST_PATH_UNITS) {
        return failed(id, ClipboardError::TooLarge);
    }
    let text = |units: &Units| WireText::from_utf16(units);
    Answer::ClipboardContent(ClipboardLinkHelperMessageClipboardContent {
        id,
        token: files.token.into(),
        mode: if files.cut {
            ContentMode::Cut
        } else {
            ContentMode::Copy
        },
        paths: files.paths.iter().map(text).collect(),
        record: files.record.as_ref().map(text),
    })
}
