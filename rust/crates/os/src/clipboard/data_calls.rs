//! The functions of `IDataObject`: what another program asks of an offer. Nothing can be set.

use std::ffi::c_void;

use windows_sys::Win32::System::Com::{FORMATETC, STGMEDIUM};
use windows_sys::Win32::UI::Shell::SHCreateStdEnumFmtEtc;
use windows_sys::core::{BOOL, HRESULT};

use super::com::{
    DATA_S_SAMEFORMATETC, DV_E_FORMATETC, E_NOTIMPL, E_OUTOFMEMORY, E_POINTER,
    OLE_E_ADVISENOTSUPPORTED, S_OK, UnknownVtbl, give_nothing,
};
use super::data_object::{
    CONTENT_ASPECT, HGLOBAL_MEDIUM, STREAM_MEDIUM, add_ref, object, query_interface, release,
};
use super::windows::global_of;

#[repr(C)]
pub(super) struct DataVtbl {
    pub(super) unknown: UnknownVtbl,
    pub(super) get_data:
        unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
    get_data_here:
        unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
    pub(super) query_get_data: unsafe extern "system" fn(*mut c_void, *const FORMATETC) -> HRESULT,
    canonical: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut FORMATETC) -> HRESULT,
    set_data:
        unsafe extern "system" fn(*mut c_void, *const FORMATETC, *const STGMEDIUM, BOOL) -> HRESULT,
    pub(super) enum_format:
        unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    advise: unsafe extern "system" fn(
        *mut c_void,
        *const FORMATETC,
        u32,
        *mut c_void,
        *mut u32,
    ) -> HRESULT,
    unadvise: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
    enum_advise: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

pub(super) static DATA: DataVtbl = DataVtbl {
    unknown: UnknownVtbl {
        query_interface,
        add_ref,
        release,
    },
    get_data,
    get_data_here,
    query_get_data,
    canonical,
    set_data,
    enum_format,
    advise,
    unadvise,
    enum_advise,
};

unsafe extern "system" fn get_data(
    this: *mut c_void,
    asked: *const FORMATETC,
    medium: *mut STGMEDIUM,
) -> HRESULT {
    // SAFETY: COM passes a format, or null.
    let Some(asked) = (unsafe { asked.as_ref() }) else {
        return E_POINTER;
    };
    if medium.is_null() {
        return E_POINTER;
    }
    // SAFETY: all of `STGMEDIUM` may be zero, and the caller gives a place for one.
    unsafe { medium.write_bytes(0, 1) };
    // SAFETY: written above.
    let medium = unsafe { &mut *medium };
    // SAFETY: COM calls only an object that has a reference.
    let object = unsafe { object(this) };
    let Some(kind) = object.medium(asked) else {
        return DV_E_FORMATETC;
    };
    if kind == STREAM_MEDIUM {
        match object.stream(asked.lindex) {
            Ok(stream) => medium.u.pstm = stream,
            Err(result) => return result,
        }
    } else {
        let bytes = match object.bytes(asked.cfFormat) {
            Ok(bytes) => bytes,
            Err(result) => return result,
        };
        let Some(global) = global_of(&bytes) else {
            return E_OUTOFMEMORY;
        };
        medium.u.hGlobal = global;
    }
    // The receiver frees what it got: there is no object of ours to do it.
    medium.tymed = kind;
    S_OK
}

unsafe extern "system" fn query_get_data(this: *mut c_void, asked: *const FORMATETC) -> HRESULT {
    // SAFETY: COM passes a format, or null.
    let Some(asked) = (unsafe { asked.as_ref() }) else {
        return E_POINTER;
    };
    // SAFETY: COM calls only an object that has a reference.
    let object = unsafe { object(this) };
    object.medium(asked).map_or(DV_E_FORMATETC, |_| S_OK)
}

unsafe extern "system" fn enum_format(
    this: *mut c_void,
    direction: u32,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: COM passes a place for one pointer, or null.
    unsafe { give_nothing(out) };
    // 1: what can be got. Nothing can be set.
    if direction != 1 {
        return E_NOTIMPL;
    }
    // SAFETY: COM calls only an object that has a reference.
    let formats = unsafe { object(this) }.formats;
    let format = |format: u16, medium: u32| FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: CONTENT_ASPECT,
        lindex: -1,
        tymed: medium,
    };
    let all = [
        format(formats.list, HGLOBAL_MEDIUM),
        format(formats.contents, STREAM_MEDIUM),
        format(formats.effect, HGLOBAL_MEDIUM),
        format(formats.record, HGLOBAL_MEDIUM),
    ];
    // SAFETY: the array lives over the call, which copies it, and `out` is COM's place for one pointer.
    unsafe { SHCreateStdEnumFmtEtc(4, all.as_ptr(), out) }
}

unsafe extern "system" fn canonical(
    _: *mut c_void,
    asked: *const FORMATETC,
    out: *mut FORMATETC,
) -> HRESULT {
    if asked.is_null() || out.is_null() {
        return E_POINTER;
    }
    // SAFETY: both are formats of the caller.
    unsafe {
        out.write(asked.read());
        (*out).ptd = std::ptr::null_mut();
    }
    DATA_S_SAMEFORMATETC
}

unsafe extern "system" fn get_data_here(
    _: *mut c_void,
    _: *const FORMATETC,
    _: *mut STGMEDIUM,
) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn set_data(
    _: *mut c_void,
    _: *const FORMATETC,
    _: *const STGMEDIUM,
    _: BOOL,
) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn advise(
    _: *mut c_void,
    _: *const FORMATETC,
    _: u32,
    _: *mut c_void,
    _: *mut u32,
) -> HRESULT {
    OLE_E_ADVISENOTSUPPORTED
}

unsafe extern "system" fn unadvise(_: *mut c_void, _: u32) -> HRESULT {
    OLE_E_ADVISENOTSUPPORTED
}

unsafe extern "system" fn enum_advise(_: *mut c_void, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: COM passes a place for one pointer, or null.
    unsafe { give_nothing(out) };
    OLE_E_ADVISENOTSUPPORTED
}
