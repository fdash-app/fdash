//! `IDataObjectAsyncCapability`: says that the offer can be read in the background, so that Explorer's window
//! does not wait while a large file comes.

use std::ffi::c_void;

use windows_sys::core::{BOOL, GUID, HRESULT};

use super::com::{E_POINTER, S_OK, UnknownVtbl};
use super::data_object::{add_ref, first, object, query_interface, release};

#[repr(C)]
pub(super) struct AsyncVtbl {
    pub(super) unknown: UnknownVtbl,
    set_mode: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    pub(super) get_mode: unsafe extern "system" fn(*mut c_void, *mut BOOL) -> HRESULT,
    pub(super) start: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    pub(super) in_operation: unsafe extern "system" fn(*mut c_void, *mut BOOL) -> HRESULT,
    pub(super) end: unsafe extern "system" fn(*mut c_void, HRESULT, *mut c_void, u32) -> HRESULT,
}

pub(super) static ASYNC: AsyncVtbl = AsyncVtbl {
    unknown: UnknownVtbl {
        query_interface: async_query_interface,
        add_ref: async_add_ref,
        release: async_release,
    },
    set_mode,
    get_mode,
    start,
    in_operation,
    end,
};

unsafe extern "system" fn async_query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: this is the second interface, and COM's other pointers go on as they came.
    unsafe { query_interface(first(this), iid, out) }
}

unsafe extern "system" fn async_add_ref(this: *mut c_void) -> u32 {
    // SAFETY: this is the second interface of an object with a reference.
    unsafe { add_ref(first(this)) }
}

unsafe extern "system" fn async_release(this: *mut c_void) -> u32 {
    // SAFETY: as above.
    unsafe { release(first(this)) }
}

unsafe extern "system" fn set_mode(this: *mut c_void, background: BOOL) -> HRESULT {
    // SAFETY: the second interface of an object with a reference.
    let object = unsafe { object(first(this)) };
    object.background.set(background != 0);
    S_OK
}

unsafe extern "system" fn get_mode(this: *mut c_void, background: *mut BOOL) -> HRESULT {
    // SAFETY: the second interface of an object with a reference.
    let object = unsafe { object(first(this)) };
    // SAFETY: COM passes a place for the answer, or null.
    let Some(background) = (unsafe { background.as_mut() }) else {
        return E_POINTER;
    };
    // `VARIANT_TRUE` is -1.
    *background = if object.background.get() { -1 } else { 0 };
    S_OK
}

unsafe extern "system" fn start(this: *mut c_void, _: *mut c_void) -> HRESULT {
    // SAFETY: the second interface of an object with a reference.
    unsafe { object(first(this)) }.running.set(true);
    S_OK
}

unsafe extern "system" fn in_operation(this: *mut c_void, running: *mut BOOL) -> HRESULT {
    // SAFETY: the second interface of an object with a reference.
    let object = unsafe { object(first(this)) };
    // SAFETY: COM passes a place for the answer, or null.
    let Some(running) = (unsafe { running.as_mut() }) else {
        return E_POINTER;
    };
    *running = if object.running.get() { -1 } else { 0 };
    S_OK
}

unsafe extern "system" fn end(this: *mut c_void, _: HRESULT, _: *mut c_void, _: u32) -> HRESULT {
    // SAFETY: the second interface of an object with a reference.
    unsafe { object(first(this)) }.running.set(false);
    S_OK
}
