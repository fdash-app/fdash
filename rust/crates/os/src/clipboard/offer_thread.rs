//! A thread for each offer: it puts the data object on the clipboard with OLE and serves it until nobody holds
//! the object or a stream of it any more. So a paste that runs goes on when something else is copied, and a new
//! copy never waits for it.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use windows_sys::Win32::System::Ole::{
    OleInitialize, OleIsCurrentClipboard, OleSetClipboard, OleUninitialize,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW,
    PostThreadMessageW, TranslateMessage, WM_APP,
};

use super::com::{Live, UnknownVtbl, WM_NO_OBJECTS};
use super::data_object::data_object;
use super::{ClipboardError, OfferSource, Units};

/// Told to take the offer back from the clipboard, if it is still there, and to end.
const WM_TAKE_BACK: u32 = WM_APP + 2;
const CLIPBRD_E_CANT_OPEN: i32 = 0x8004_01d0_u32.cast_signed();
const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_millis(20);

/// Lets what the system sends to this thread be answered while it waits for something else. Calls of other
/// programs stay in the queue.
pub(super) fn answer_the_system() {
    // SAFETY: all of `MSG` may be zero; looking runs what was sent and takes nothing out.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        PeekMessageW(
            &raw mut message,
            null_mut(),
            0,
            0,
            PM_NOREMOVE | PM_QS_SENDMESSAGE,
        );
    }
}

#[derive(Debug)]
struct Offer {
    thread: u32,
    serving: JoinHandle<()>,
}

/// The offers of this process.
#[derive(Debug, Default)]
pub struct Offers {
    offers: Vec<Offer>,
}

impl Offers {
    /// Replaces what the clipboard holds with the files of `source` and `record`. They can be pasted while this
    /// process runs.
    pub fn offer(
        &mut self,
        record: &[u16],
        source: Arc<dyn OfferSource>,
    ) -> Result<(), ClipboardError> {
        if record.contains(&0) {
            return Err(ClipboardError::Failed);
        }
        self.offers.retain(|offer| !offer.serving.is_finished());
        let (ready, started) = channel();
        let record: Units = record.to_vec();
        let serving = std::thread::Builder::new()
            .name("offer".into())
            .spawn(move || serve(&record, source, &ready))
            .map_err(|_| ClipboardError::Failed)?;
        let thread = started.recv().map_err(|_| ClipboardError::Failed)??;
        self.offers.push(Offer { thread, serving });
        Ok(())
    }

    /// Takes back what is still on the clipboard and ends the threads. Pastes that run fail.
    pub fn close(&mut self) {
        for offer in self.offers.drain(..) {
            if !offer.serving.is_finished() {
                // SAFETY: a message without pointers; a thread that is gone refuses it.
                unsafe { PostThreadMessageW(offer.thread, WM_TAKE_BACK, 0, 0) };
            }
            let _ended = offer.serving.join();
        }
    }
}

impl Drop for Offers {
    fn drop(&mut self) {
        self.close();
    }
}

fn serve(
    record: &[u16],
    source: Arc<dyn OfferSource>,
    ready: &Sender<Result<u32, ClipboardError>>,
) {
    // SAFETY: the first call of COM on this thread.
    if unsafe { OleInitialize(null()) } < 0 {
        let _told = ready.send(Err(ClipboardError::Failed));
        return;
    }
    // SAFETY: has no requirement.
    let thread = unsafe { GetCurrentThreadId() };
    // The queue has to be there before anything is posted to the thread.
    answer_the_system();
    let live = Live::of_thread(thread);
    match put(record, source, &live) {
        Ok(()) => {
            let _told = ready.send(Ok(thread));
            pump(&live);
        }
        Err(error) => {
            let _told = ready.send(Err(error));
        }
    }
    // SAFETY: initialized above, on this thread.
    unsafe { OleUninitialize() };
}

/// Puts a data object on the clipboard, which then holds the only reference.
fn put(
    record: &[u16],
    source: Arc<dyn OfferSource>,
    live: &Arc<Live>,
) -> Result<(), ClipboardError> {
    let object = data_object(record, source, live)?;
    let mut result = 0;
    for attempt in 0..TRIES {
        if attempt > 0 {
            #[expect(clippy::disallowed_methods, reason = "waits for another program")]
            std::thread::sleep(PAUSE);
        }
        // SAFETY: a data object of this thread, which has a reference.
        result = unsafe { OleSetClipboard(object) };
        if result != CLIPBRD_E_CANT_OPEN {
            break;
        }
    }
    // SAFETY: the reference of its maker is given back; an object starts with a pointer to its functions.
    unsafe { ((**object.cast::<*const UnknownVtbl>()).release)(object) };
    match result {
        0.. => Ok(()),
        CLIPBRD_E_CANT_OPEN => Err(ClipboardError::Busy),
        _ => Err(ClipboardError::Failed),
    }
}

fn pump(live: &Live) {
    loop {
        // SAFETY: all of `MSG` may be zero.
        let mut message: MSG = unsafe { std::mem::zeroed() };
        // SAFETY: a place for one message of this thread.
        if unsafe { GetMessageW(&raw mut message, null_mut(), 0, 0) } <= 0 {
            return;
        }
        match message.message {
            WM_NO_OBJECTS if message.hwnd.is_null() && live.objects() == 0 => return,
            WM_TAKE_BACK if message.hwnd.is_null() => {
                take_back(live.data.load(Ordering::Acquire));
                return;
            }
            // SAFETY: the message just read.
            _ => unsafe {
                TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            },
        }
    }
}

fn take_back(object: *mut c_void) {
    // SAFETY: `object` is null or alive: objects are freed on this thread only, which is here.
    if !object.is_null() && unsafe { OleIsCurrentClipboard(object) } == 0 {
        // SAFETY: empties the clipboard, which is this thread's.
        unsafe { OleSetClipboard(null_mut()) };
    }
}
