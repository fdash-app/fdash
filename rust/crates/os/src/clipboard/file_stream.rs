//! One offered file as an `IStream`, read only. Calls come on the thread that serves the offer.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::System::Com::{STATSTG, STGTY_STREAM};
use windows_sys::core::{GUID, HRESULT};

use super::FileReader;
use super::com::{Counted, E_FAIL, E_NOINTERFACE, E_NOTIMPL, E_POINTER, IID_SEQUENTIAL_STREAM};
use super::com::{IID_STREAM, IID_UNKNOWN, Live, S_FALSE, S_OK, STG_E_ACCESSDENIED};
use super::com::{STG_E_INVALIDFUNCTION, STG_E_READFAULT, UnknownVtbl, give, same};
use super::offer_thread::answer_the_system;

#[repr(C)]
pub(super) struct StreamVtbl {
    pub(super) unknown: UnknownVtbl,
    pub(super) read: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut u32) -> HRESULT,
    write: unsafe extern "system" fn(*mut c_void, *const c_void, u32, *mut u32) -> HRESULT,
    pub(super) seek: unsafe extern "system" fn(*mut c_void, i64, u32, *mut u64) -> HRESULT,
    set_size: unsafe extern "system" fn(*mut c_void, u64) -> HRESULT,
    copy_to:
        unsafe extern "system" fn(*mut c_void, *mut c_void, u64, *mut u64, *mut u64) -> HRESULT,
    commit: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
    revert: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    lock_region: unsafe extern "system" fn(*mut c_void, u64, u64, u32) -> HRESULT,
    unlock_region: unsafe extern "system" fn(*mut c_void, u64, u64, u32) -> HRESULT,
    pub(super) stat: unsafe extern "system" fn(*mut c_void, *mut STATSTG, u32) -> HRESULT,
    pub(super) clone: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct FileStream {
    vtbl: *const StreamVtbl,
    references: AtomicU32,
    reader: RefCell<FileReader>,
    counted: Counted,
}

static VTBL: StreamVtbl = StreamVtbl {
    unknown: UnknownVtbl {
        query_interface,
        add_ref,
        release,
    },
    read,
    write,
    seek,
    set_size,
    copy_to,
    commit,
    revert,
    lock_region,
    unlock_region,
    stat,
    clone,
};

/// A new stream with one reference, the caller's.
pub(super) fn file_stream(reader: FileReader, live: &Arc<Live>) -> *mut c_void {
    Box::into_raw(Box::new(FileStream {
        vtbl: &raw const VTBL,
        references: AtomicU32::new(1),
        reader: RefCell::new(reader),
        counted: Counted::new(live),
    }))
    .cast()
}

/// # Safety
/// `this` is a stream of [`file_stream`] that still has a reference.
unsafe fn stream<'a>(this: *mut c_void) -> &'a FileStream {
    // SAFETY: as the caller says.
    unsafe { &*this.cast::<FileStream>() }
}

unsafe extern "system" fn query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: COM passes an identifier, or null.
    let Some(iid) = (unsafe { iid.as_ref() }) else {
        return E_POINTER;
    };
    let known = [IID_UNKNOWN, IID_STREAM, IID_SEQUENTIAL_STREAM];
    if out.is_null() || !known.iter().any(|known| same(iid, known)) {
        // SAFETY: COM passes a place for one pointer, or null.
        unsafe { super::com::give_nothing(out) };
        return E_NOINTERFACE;
    }
    // SAFETY: `this` is alive during the call, and `out` is not null.
    unsafe {
        add_ref(this);
        give(out, this)
    }
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: COM calls only an object that has a reference.
    let stream = unsafe { stream(this) };
    stream.references.fetch_add(1, Ordering::AcqRel) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: COM calls only an object that has a reference.
    let left = unsafe { stream(this) }
        .references
        .fetch_sub(1, Ordering::AcqRel)
        - 1;
    if left == 0 {
        // SAFETY: made by `Box::into_raw`, and that was the last reference.
        drop(unsafe { Box::from_raw(this.cast::<FileStream>()) });
    }
    left
}

unsafe extern "system" fn read(
    this: *mut c_void,
    buffer: *mut c_void,
    length: u32,
    count: *mut u32,
) -> HRESULT {
    // SAFETY: COM passes a place for the count, or null.
    if let Some(count) = unsafe { count.as_mut() } {
        *count = 0;
    }
    if buffer.is_null() {
        return E_POINTER;
    }
    // SAFETY: COM calls only an object that has a reference.
    let stream = unsafe { stream(this) };
    let Ok(mut reader) = stream.reader.try_borrow_mut() else {
        return E_FAIL;
    };
    // SAFETY: the caller of `Read` gives `length` bytes that nothing else touches during the call.
    let target = unsafe { std::slice::from_raw_parts_mut(buffer.cast::<u8>(), length as usize) };
    let Ok(filled) = reader.read(target, &mut answer_the_system) else {
        return STG_E_READFAULT;
    };
    let filled = u32::try_from(filled).unwrap_or(length);
    // SAFETY: as above.
    if let Some(count) = unsafe { count.as_mut() } {
        *count = filled;
    }
    if filled == length { S_OK } else { S_FALSE }
}

unsafe extern "system" fn seek(this: *mut c_void, by: i64, origin: u32, now: *mut u64) -> HRESULT {
    // SAFETY: COM calls only an object that has a reference.
    let stream = unsafe { stream(this) };
    let Ok(mut reader) = stream.reader.try_borrow_mut() else {
        return E_FAIL;
    };
    let base = match origin {
        0 => Some(0),
        1 => Some(reader.position()),
        2 => reader.size(),
        _ => None,
    };
    // From the start the offset is read as unsigned.
    let position = base.and_then(|base| {
        if origin == 0 {
            Some(by.cast_unsigned())
        } else {
            base.checked_add_signed(by)
        }
    });
    let Some(position) = position else {
        return STG_E_INVALIDFUNCTION;
    };
    reader.seek(position);
    // SAFETY: COM passes a place for the position, or null.
    if let Some(now) = unsafe { now.as_mut() } {
        *now = position;
    }
    S_OK
}

unsafe extern "system" fn stat(this: *mut c_void, stat: *mut STATSTG, _flag: u32) -> HRESULT {
    if stat.is_null() {
        return E_POINTER;
    }
    // SAFETY: COM calls only an object that has a reference.
    let stream = unsafe { stream(this) };
    let Ok(reader) = stream.reader.try_borrow() else {
        return E_FAIL;
    };
    // SAFETY: all of `STATSTG` may be zero, and the caller gives a place for one. Its name stays null.
    unsafe { stat.write_bytes(0, 1) };
    // SAFETY: written above.
    let stat = unsafe { &mut *stat };
    stat.r#type = STGTY_STREAM.cast_unsigned();
    stat.cbSize = reader.size().unwrap_or_default();
    S_OK
}

unsafe extern "system" fn clone(this: *mut c_void, out: *mut *mut c_void) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: COM calls only an object that has a reference.
    let stream = unsafe { stream(this) };
    let Ok(reader) = stream.reader.try_borrow() else {
        return E_FAIL;
    };
    let copy = file_stream(reader.duplicate(), &stream.counted.0);
    // SAFETY: `out` is not null.
    unsafe { give(out, copy) }
}

unsafe extern "system" fn write(_: *mut c_void, _: *const c_void, _: u32, _: *mut u32) -> HRESULT {
    STG_E_ACCESSDENIED
}

unsafe extern "system" fn set_size(_: *mut c_void, _: u64) -> HRESULT {
    STG_E_ACCESSDENIED
}

unsafe extern "system" fn copy_to(
    _: *mut c_void,
    _: *mut c_void,
    _: u64,
    _: *mut u64,
    _: *mut u64,
) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn commit(_: *mut c_void, _: u32) -> HRESULT {
    S_OK
}

unsafe extern "system" fn revert(_: *mut c_void) -> HRESULT {
    S_OK
}

unsafe extern "system" fn lock_region(_: *mut c_void, _: u64, _: u64, _: u32) -> HRESULT {
    STG_E_INVALIDFUNCTION
}

unsafe extern "system" fn unlock_region(_: *mut c_void, _: u64, _: u64, _: u32) -> HRESULT {
    STG_E_INVALIDFUNCTION
}
