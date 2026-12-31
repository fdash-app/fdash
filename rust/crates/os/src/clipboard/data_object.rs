//! The object of an offer: the list of the files, a stream for each, copy as the effect and fdash's own record.
//! The list is asked from the source only when somebody wants it. Its functions for other programs are in
//! `data_calls.rs` and, for reading in the background, in `background.rs`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::System::Com::FORMATETC;
use windows_sys::core::{GUID, HRESULT};

use super::background::{ASYNC, AsyncVtbl};
use super::com::{
    Counted, DV_E_LINDEX, E_FAIL, E_NOINTERFACE, E_POINTER, IID_ASYNC_CAPABILITY, IID_DATA_OBJECT,
    IID_UNKNOWN, Live, give, give_nothing, same,
};
use super::data_calls::{DATA, DataVtbl};
use super::file_stream::file_stream;
use super::offer_thread::answer_the_system;
use super::windows::{effect_format, record_format, registered};
use super::{ClipboardError, DROP_COPY, FileReader, OfferSource, OfferedItem, descriptor};

pub(super) const HGLOBAL_MEDIUM: u32 = 1;
pub(super) const STREAM_MEDIUM: u32 = 4;
pub(super) const CONTENT_ASPECT: u32 = 1;

#[derive(Debug, Clone, Copy)]
pub(super) struct Formats {
    pub(super) list: u16,
    pub(super) contents: u16,
    pub(super) effect: u16,
    pub(super) record: u16,
}

impl Formats {
    fn register() -> Result<Self, ClipboardError> {
        let small = |format: u32| u16::try_from(format).map_err(|_| ClipboardError::Failed);
        Ok(Self {
            list: small(registered("FileGroupDescriptorW")?)?,
            contents: small(registered("FileContents")?)?,
            effect: small(effect_format()?)?,
            record: small(record_format()?)?,
        })
    }
}

/// Two interfaces, each at its own pointer: the second is one pointer into the object.
#[repr(C)]
pub(super) struct DataObject {
    data: *const DataVtbl,
    asynchronous: *const AsyncVtbl,
    references: AtomicU32,
    pub(super) formats: Formats,
    record: Vec<u8>,
    source: Arc<dyn OfferSource>,
    listed: RefCell<Option<Arc<[OfferedItem]>>>,
    pub(super) background: Cell<bool>,
    pub(super) running: Cell<bool>,
    counted: Counted,
}

/// A new object with one reference, the caller's. `record` is what stands under fdash's own format.
pub(super) fn data_object(
    record: &[u16],
    source: Arc<dyn OfferSource>,
    live: &Arc<Live>,
) -> Result<*mut c_void, ClipboardError> {
    let record = record.iter().copied().chain([0]);
    let object = Box::into_raw(Box::new(DataObject {
        data: &raw const DATA,
        asynchronous: &raw const ASYNC,
        references: AtomicU32::new(1),
        formats: Formats::register()?,
        record: record.flat_map(u16::to_le_bytes).collect(),
        source,
        listed: RefCell::new(None),
        background: Cell::new(true),
        running: Cell::new(false),
        counted: Counted::new(live),
    }))
    .cast::<c_void>();
    live.data.store(object, Ordering::Release);
    Ok(object)
}

/// # Safety
/// `this` is the first interface of a [`data_object`] that still has a reference.
pub(super) unsafe fn object<'a>(this: *mut c_void) -> &'a DataObject {
    // SAFETY: as the caller says.
    unsafe { &*this.cast::<DataObject>() }
}

/// # Safety
/// `this` is the second interface of such an object.
pub(super) unsafe fn first(this: *mut c_void) -> *mut c_void {
    // SAFETY: the second pointer of the object lies one pointer after its start.
    unsafe { this.cast::<*const c_void>().sub(1).cast() }
}

pub(super) unsafe extern "system" fn query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: COM passes a place for one pointer, or null.
    unsafe { give_nothing(out) };
    // SAFETY: COM passes an identifier, or null.
    let Some(iid) = (unsafe { iid.as_ref() }) else {
        return E_POINTER;
    };
    let interface = if same(iid, &IID_UNKNOWN) || same(iid, &IID_DATA_OBJECT) {
        this
    } else if same(iid, &IID_ASYNC_CAPABILITY) {
        // SAFETY: inside the same object.
        unsafe { this.cast::<*const c_void>().add(1).cast() }
    } else {
        return E_NOINTERFACE;
    };
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: `this` is alive during the call, and `out` is not null.
    unsafe {
        add_ref(this);
        give(out, interface)
    }
}

pub(super) unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: COM calls only an object that has a reference.
    let object = unsafe { object(this) };
    object.references.fetch_add(1, Ordering::AcqRel) + 1
}

pub(super) unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: COM calls only an object that has a reference.
    let left = unsafe { object(this) }
        .references
        .fetch_sub(1, Ordering::AcqRel)
        - 1;
    if left == 0 {
        // SAFETY: made by `Box::into_raw`, and that was the last reference.
        let object = unsafe { Box::from_raw(this.cast::<DataObject>()) };
        object
            .counted
            .0
            .data
            .store(std::ptr::null_mut(), Ordering::Release);
    }
    left
}

impl DataObject {
    fn items(&self) -> Result<Arc<[OfferedItem]>, HRESULT> {
        let listed = self.listed.try_borrow().map_err(|_| E_FAIL)?.clone();
        if let Some(listed) = listed {
            return Ok(listed);
        }
        // Nothing is borrowed while it waits: the system may ask for something else meanwhile.
        let listed: Arc<[OfferedItem]> = self
            .source
            .list(&mut answer_the_system)
            .map_err(|_| E_FAIL)?
            .into();
        *self.listed.try_borrow_mut().map_err(|_| E_FAIL)? = Some(Arc::clone(&listed));
        Ok(listed)
    }

    /// The medium a format is given in, or `None` when it is not given at all.
    pub(super) fn medium(&self, asked: &FORMATETC) -> Option<u32> {
        let formats = self.formats;
        let medium = if asked.cfFormat == formats.contents {
            STREAM_MEDIUM
        } else if [formats.list, formats.effect, formats.record].contains(&asked.cfFormat) {
            HGLOBAL_MEDIUM
        } else {
            return None;
        };
        (asked.dwAspect == CONTENT_ASPECT && asked.tymed & medium != 0).then_some(medium)
    }

    pub(super) fn bytes(&self, format: u16) -> Result<Vec<u8>, HRESULT> {
        if format == self.formats.list {
            descriptor(&self.items()?).map_err(|_| E_FAIL)
        } else if format == self.formats.effect {
            Ok(DROP_COPY.to_le_bytes().to_vec())
        } else {
            Ok(self.record.clone())
        }
    }

    pub(super) fn stream(&self, index: i32) -> Result<*mut c_void, HRESULT> {
        let index = usize::try_from(index).map_err(|_| DV_E_LINDEX)?;
        let items = self.items()?;
        let item = items.get(index).filter(|item| !item.folder);
        let item = item.ok_or(DV_E_LINDEX)?;
        let reader = FileReader::new(Arc::clone(&self.source), index, item.size);
        Ok(file_stream(reader, &self.counted.0))
    }
}

#[cfg(test)]
#[path = "data_object_tests.rs"]
mod tests;
