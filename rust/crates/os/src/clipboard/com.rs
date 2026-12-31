//! What the COM objects of an offer share: results, identifiers, the functions every object has, and a count of
//! the objects that are alive, by which the thread that serves them knows when it is done.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};
use windows_sys::core::{GUID, HRESULT};

pub(super) const S_OK: HRESULT = 0;
pub(super) const S_FALSE: HRESULT = 1;
pub(super) const DATA_S_SAMEFORMATETC: HRESULT = 0x0004_0130;
pub(super) const E_NOTIMPL: HRESULT = 0x8000_4001_u32.cast_signed();
pub(super) const E_NOINTERFACE: HRESULT = 0x8000_4002_u32.cast_signed();
pub(super) const E_POINTER: HRESULT = 0x8000_4003_u32.cast_signed();
pub(super) const E_FAIL: HRESULT = 0x8000_4005_u32.cast_signed();
pub(super) const E_OUTOFMEMORY: HRESULT = 0x8007_000e_u32.cast_signed();
pub(super) const DV_E_FORMATETC: HRESULT = 0x8004_0064_u32.cast_signed();
pub(super) const DV_E_LINDEX: HRESULT = 0x8004_0068_u32.cast_signed();
pub(super) const OLE_E_ADVISENOTSUPPORTED: HRESULT = 0x8004_0003_u32.cast_signed();
pub(super) const STG_E_INVALIDFUNCTION: HRESULT = 0x8003_0001_u32.cast_signed();
pub(super) const STG_E_ACCESSDENIED: HRESULT = 0x8003_0005_u32.cast_signed();
pub(super) const STG_E_READFAULT: HRESULT = 0x8003_001e_u32.cast_signed();

pub(super) const IID_UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
pub(super) const IID_DATA_OBJECT: GUID = GUID::from_u128(0x0000010e_0000_0000_c000_000000000046);
pub(super) const IID_STREAM: GUID = GUID::from_u128(0x0000000c_0000_0000_c000_000000000046);
pub(super) const IID_SEQUENTIAL_STREAM: GUID =
    GUID::from_u128(0x0c733a30_2a1c_11ce_ade5_00aa0044773d);
pub(super) const IID_ASYNC_CAPABILITY: GUID =
    GUID::from_u128(0x3d8b0590_f691_11d2_8ea9_006097df5bd4);

/// Posted to the serving thread when its last object is gone.
pub(super) const WM_NO_OBJECTS: u32 = WM_APP + 1;

#[repr(C)]
pub(super) struct UnknownVtbl {
    pub(super) query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub(super) add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub(super) release: unsafe extern "system" fn(*mut c_void) -> u32,
}

pub(super) fn same(left: &GUID, right: &GUID) -> bool {
    (left.data1, left.data2, left.data3, left.data4)
        == (right.data1, right.data2, right.data3, right.data4)
}

/// The objects one thread serves.
#[derive(Debug, Default)]
pub(super) struct Live {
    /// The thread to tell when the last is gone; 0: nobody.
    thread: u32,
    objects: AtomicUsize,
    /// The data object, while it is alive.
    pub(super) data: AtomicPtr<c_void>,
}

impl Live {
    pub(super) fn of_thread(thread: u32) -> Arc<Self> {
        Arc::new(Self {
            thread,
            ..Self::default()
        })
    }

    pub(super) fn objects(&self) -> usize {
        self.objects.load(Ordering::Acquire)
    }
}

/// Held by each object for as long as it lives.
#[derive(Debug)]
pub(super) struct Counted(pub(super) Arc<Live>);

impl Counted {
    pub(super) fn new(live: &Arc<Live>) -> Self {
        live.objects.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(live))
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        if self.0.objects.fetch_sub(1, Ordering::AcqRel) == 1 && self.0.thread != 0 {
            // SAFETY: a message without pointers; a thread that is gone refuses it.
            unsafe { PostThreadMessageW(self.0.thread, WM_NO_OBJECTS, 0, 0) };
        }
    }
}

/// Gives `object` to the caller of a `QueryInterface` or of what makes an object.
///
/// # Safety
/// `out` is null or a place for one pointer.
pub(super) unsafe fn give(out: *mut *mut c_void, object: *mut c_void) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: not null, and the caller says it holds one pointer.
    unsafe { out.write(object) };
    if object.is_null() {
        E_NOINTERFACE
    } else {
        S_OK
    }
}

/// `give` of nothing, before a call that may fail.
///
/// # Safety
/// As [`give`].
pub(super) unsafe fn give_nothing(out: *mut *mut c_void) {
    if !out.is_null() {
        // SAFETY: not null, and the caller says it holds one pointer.
        unsafe { out.write(null_mut()) };
    }
}
