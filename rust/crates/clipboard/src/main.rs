//! `fdash-clipboard`, which only the desktop app starts: the link is its stdin and stdout.

use std::io::{self, Write as _};
use std::process::ExitCode;
use std::sync::Arc;

use fdash_clipboard::{Clipboard, serve};
use fdash_os::clipboard::{ClipboardError, ClipboardFiles, ClipboardLimits, OfferSource, Units};

/// The clipboard of Windows. On other systems the app does not start this program, and every call fails.
#[derive(Debug, Default)]
struct SystemClipboard {
    #[cfg(windows)]
    offers: fdash_os::clipboard::Offers,
}

#[cfg(windows)]
impl Clipboard for SystemClipboard {
    fn write(&mut self, cut: bool, record: &[u16], paths: &[Units]) -> Result<(), ClipboardError> {
        fdash_os::clipboard::write_clipboard(cut, record, paths)
    }

    fn read(&mut self, limits: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError> {
        fdash_os::clipboard::read_clipboard(limits)
    }

    fn clear(&mut self, token: u32) -> Result<bool, ClipboardError> {
        fdash_os::clipboard::clear_clipboard(token)
    }

    fn offer(
        &mut self,
        record: &[u16],
        source: Arc<dyn OfferSource>,
    ) -> Result<(), ClipboardError> {
        self.offers.offer(record, source)
    }

    fn close(&mut self) {
        self.offers.close();
    }
}

#[cfg(not(windows))]
impl Clipboard for SystemClipboard {
    fn write(&mut self, _: bool, _: &[u16], _: &[Units]) -> Result<(), ClipboardError> {
        Err(ClipboardError::Failed)
    }

    fn read(&mut self, _: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError> {
        Err(ClipboardError::Failed)
    }

    fn clear(&mut self, _: u32) -> Result<bool, ClipboardError> {
        Err(ClipboardError::Failed)
    }

    fn offer(&mut self, _: &[u16], _: Arc<dyn OfferSource>) -> Result<(), ClipboardError> {
        Err(ClipboardError::Failed)
    }

    fn close(&mut self) {}
}

fn main() -> ExitCode {
    match serve(io::stdin(), io::stdout(), &mut SystemClipboard::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // What went wrong, without anything of the messages. A closed stderr changes nothing.
            let _ = writeln!(io::stderr(), "fdash-clipboard: {error:?}");
            ExitCode::FAILURE
        }
    }
}
