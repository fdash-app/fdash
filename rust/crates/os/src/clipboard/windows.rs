//! The calls of the clipboard of Windows. All formats are set in one opening, so they stay after the process ends.
//! What is read was written by any program, so sizes are checked before anything is read.

use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};

use super::{ClipboardError, ClipboardFiles, ClipboardLimits, Units};
use super::{DROP_COPY, DROP_MOVE, drop_files, is_cut, paths_of_drop_files};

const CF_HDROP: u32 = 15;
const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_millis(20);
/// More bytes of names than this are not taken in.
const MOST_DROP_BYTES: usize = 16 * 1024 * 1024;
/// What the size of a block of memory may be over what was asked for.
const SLACK: usize = 4096;

fn wide(text: &str) -> Units {
    text.encode_utf16().chain([0]).collect()
}

pub(super) fn registered(name: &str) -> Result<u32, ClipboardError> {
    let name = wide(name);
    // SAFETY: `name` is a text with a terminator that lives over the call.
    let format = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
    (format != 0)
        .then_some(format)
        .ok_or(ClipboardError::Failed)
}

/// A block of global memory that holds `bytes`, the caller's to free or to give away.
pub(super) fn global_of(bytes: &[u8]) -> Option<HANDLE> {
    // SAFETY: allocates; a failure gives null.
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
    if handle.is_null() {
        return None;
    }
    // SAFETY: `handle` was just allocated.
    let start = unsafe { GlobalLock(handle) };
    if start.is_null() {
        // SAFETY: allocated above and given to nobody.
        unsafe { GlobalFree(handle) };
        return None;
    }
    // SAFETY: the locked block has at least `bytes.len()` bytes and is not `bytes`.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), start.cast::<u8>(), bytes.len()) };
    // SAFETY: locked above.
    unsafe { GlobalUnlock(handle) };
    Some(handle)
}

/// Copy or cut, as Explorer says it.
pub(super) fn effect_format() -> Result<u32, ClipboardError> {
    registered("Preferred DropEffect")
}

pub(super) fn record_format() -> Result<u32, ClipboardError> {
    registered("fdash clipboard")
}

/// A window that only owns what is written: the system gives the clipboard no data of a process without one.
struct Owner(HWND);

impl Owner {
    fn create() -> Result<Self, ClipboardError> {
        let class = wide("STATIC");
        // SAFETY: the class is the system's own, the texts live over the call and every other pointer may be null.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        (!window.is_null())
            .then_some(Self(window))
            .ok_or(ClipboardError::Failed)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: the window was made by this thread. Without it no program waits for it to answer.
        unsafe { DestroyWindow(self.0) };
    }
}

/// The clipboard, open for this thread until dropped.
struct Opened;

#[expect(clippy::unused_self, reason = "what only an open clipboard allows")]
impl Opened {
    fn open(owner: HWND) -> Result<Self, ClipboardError> {
        for attempt in 0..TRIES {
            if attempt > 0 {
                #[expect(clippy::disallowed_methods, reason = "waits for another program")]
                std::thread::sleep(PAUSE);
            }
            // SAFETY: `owner` is null or a window of this thread.
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
        }
        Err(ClipboardError::Busy)
    }

    /// A copy of the data of `format`, or `None` when there is none.
    fn bytes(&self, format: u32, most: usize) -> Result<Option<Vec<u8>>, ClipboardError> {
        // SAFETY: has no requirement.
        if unsafe { IsClipboardFormatAvailable(format) } == 0 {
            return Ok(None);
        }
        // SAFETY: the clipboard is open; the handle stays the clipboard's and is valid until it is closed.
        let handle: HANDLE = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            return Err(ClipboardError::Failed);
        }
        // SAFETY: `handle` is a block of global memory; another one gives 0.
        let size = unsafe { GlobalSize(handle) };
        if size > most {
            return Err(ClipboardError::TooLarge);
        }
        // SAFETY: as above.
        let start = unsafe { GlobalLock(handle) };
        if size == 0 || start.is_null() {
            return Err(ClipboardError::Failed);
        }
        // SAFETY: the locked block has `size` bytes and nobody else writes it while the clipboard is open.
        let bytes = unsafe { std::slice::from_raw_parts(start.cast::<u8>(), size) }.to_vec();
        // SAFETY: locked above.
        unsafe { GlobalUnlock(handle) };
        Ok(Some(bytes))
    }

    fn set(&self, format: u32, bytes: &[u8]) -> Result<(), ClipboardError> {
        let handle = global_of(bytes).ok_or(ClipboardError::Failed)?;
        // SAFETY: the clipboard is open and owned; on success the block is the system's.
        if !unsafe { SetClipboardData(format, handle) }.is_null() {
            return Ok(());
        }
        // SAFETY: the block is still ours, as it was not given away.
        unsafe { GlobalFree(handle) };
        Err(ClipboardError::Failed)
    }

    fn empty(&self) -> Result<(), ClipboardError> {
        // SAFETY: the clipboard is open.
        let emptied = unsafe { EmptyClipboard() } != 0;
        emptied.then_some(()).ok_or(ClipboardError::Failed)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: opened by this thread.
        unsafe { CloseClipboard() };
    }
}

fn sequence() -> u32 {
    // SAFETY: has no requirement.
    unsafe { GetClipboardSequenceNumber() }
}

/// Replaces what the clipboard holds. Without paths there is no list of files, only the record.
pub fn write_clipboard(cut: bool, record: &[u16], paths: &[Units]) -> Result<(), ClipboardError> {
    if record.contains(&0) {
        return Err(ClipboardError::Failed);
    }
    let list = (!paths.is_empty()).then(|| drop_files(paths)).transpose()?;
    let (effect, own) = (effect_format()?, record_format()?);
    let record = record.iter().copied().chain([0]);
    let record: Vec<u8> = record.flat_map(u16::to_le_bytes).collect();
    let owner = Owner::create()?;
    let clipboard = Opened::open(owner.0)?;
    clipboard.empty()?;
    let written = list
        .map_or(Ok(()), |list| clipboard.set(CF_HDROP, &list))
        .and_then(|()| {
            clipboard.set(
                effect,
                &(if cut { DROP_MOVE } else { DROP_COPY }).to_le_bytes(),
            )
        })
        .and_then(|()| clipboard.set(own, &record));
    if written.is_err() {
        // A part of it would be read as the whole.
        clipboard.empty()?;
    }
    written
}

pub fn read_clipboard(limits: ClipboardLimits) -> Result<ClipboardFiles, ClipboardError> {
    let (effect, own) = (effect_format()?, record_format()?);
    let clipboard = Opened::open(null_mut())?;
    let paths = match clipboard.bytes(CF_HDROP, MOST_DROP_BYTES)? {
        Some(bytes) => paths_of_drop_files(&bytes, limits.paths)?,
        None => Vec::new(),
    };
    let effect = clipboard.bytes(effect, SLACK).ok().flatten();
    let effect =
        effect.and_then(|bytes| Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?)));
    let most = limits.record.saturating_add(1).saturating_mul(2);
    let record = clipboard
        .bytes(own, most.saturating_add(SLACK))
        .ok()
        .flatten();
    Ok(ClipboardFiles {
        cut: effect.is_some_and(is_cut),
        paths,
        record: record.and_then(|bytes| record_of(&bytes, limits.record)),
        token: sequence(),
    })
}

/// The units before the terminator, if there is one within the limit.
fn record_of(bytes: &[u8], most: usize) -> Option<Units> {
    let pairs = bytes.as_chunks::<2>().0.iter();
    let mut units = pairs.map(|pair| u16::from_le_bytes(*pair));
    let mut record = Units::new();
    for unit in units.by_ref() {
        if unit == 0 {
            return Some(record);
        }
        if record.len() == most {
            break;
        }
        record.push(unit);
    }
    None
}

/// Empties the clipboard if it is still in the state `token`; whether it did.
pub fn clear_clipboard(token: u32) -> Result<bool, ClipboardError> {
    let clipboard = Opened::open(null_mut())?;
    if sequence() != token {
        return Ok(false);
    }
    clipboard.empty()?;
    Ok(true)
}
