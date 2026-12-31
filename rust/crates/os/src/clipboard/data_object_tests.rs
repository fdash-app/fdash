//! The data object and its streams, called directly as another program would. No clipboard is opened.

#![expect(clippy::cast_possible_truncation, reason = "a test fails loudly")]

use std::ffi::c_void;
use std::ptr::{null_mut, read_unaligned};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};

use windows_sys::Win32::System::Com::{FORMATETC, STATSTG, STGMEDIUM};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::ReleaseStgMedium;
use windows_sys::core::HRESULT;

use super::super::background::AsyncVtbl;
use super::super::com::{
    DV_E_FORMATETC, DV_E_LINDEX, E_FAIL, E_NOINTERFACE, IID_ASYNC_CAPABILITY, IID_STREAM, Live,
    S_FALSE, S_OK, STG_E_INVALIDFUNCTION, STG_E_READFAULT, UnknownVtbl,
};
use super::super::data_calls::DataVtbl;
use super::super::file_stream::StreamVtbl;
use super::super::windows::registered;
use super::super::{DESCRIPTOR_BYTES, OfferSource, OfferedContent, OfferedItem, Unavailable};
use super::data_object;

/// A folder and files; each read gives a few bytes only, as a stream does.
struct Files {
    /// The size that is said and the bytes that come.
    entries: Vec<(Option<u64>, Vec<u8>)>,
    lists: AtomicUsize,
    fails: AtomicUsize,
    opened: Mutex<Vec<(usize, u64)>>,
}

struct Bytes(Vec<u8>);

impl OfferedContent for Bytes {
    fn read(&mut self, into: &mut [u8], idle: &mut dyn FnMut()) -> Result<usize, Unavailable> {
        idle();
        let count = into.len().min(self.0.len()).min(3);
        into[..count].copy_from_slice(&self.0[..count]);
        self.0.drain(..count);
        Ok(count)
    }
}

impl OfferSource for Files {
    fn list(&self, _: &mut dyn FnMut()) -> Result<Vec<OfferedItem>, Unavailable> {
        use std::sync::atomic::Ordering::SeqCst;
        self.lists.fetch_add(1, SeqCst);
        if self
            .fails
            .try_update(SeqCst, SeqCst, |left| left.checked_sub(1))
            .is_ok()
        {
            return Err(Unavailable);
        }
        let folder = OfferedItem {
            name: "d".encode_utf16().collect(),
            folder: true,
            size: None,
            modified: None,
        };
        let files = self
            .entries
            .iter()
            .enumerate()
            .skip(1)
            .map(|(at, file)| OfferedItem {
                name: format!("d\\{at}").encode_utf16().collect(),
                folder: false,
                size: file.0,
                modified: None,
            });
        Ok(std::iter::once(folder).chain(files).collect())
    }

    fn open(&self, item: usize, from: u64) -> Result<Box<dyn OfferedContent>, Unavailable> {
        self.opened.lock().unwrap().push((item, from));
        let bytes = &self.entries[item].1;
        Ok(Box::new(Bytes(
            bytes[bytes.len().min(from as usize)..].to_vec(),
        )))
    }
}

/// Item 0 is the folder; the files follow.
fn files(files: &[(Option<u64>, &str)]) -> Arc<Files> {
    let folder = (None, Vec::new());
    let rest = files
        .iter()
        .map(|(size, text)| (*size, text.as_bytes().to_vec()));
    Arc::new(Files {
        entries: std::iter::once(folder).chain(rest).collect(),
        lists: AtomicUsize::new(0),
        fails: AtomicUsize::new(0),
        opened: Mutex::new(Vec::new()),
    })
}

/// A pointer to an object, with the functions it starts with.
struct Held<V: 'static>(*mut c_void, &'static V);

impl<V> Held<V> {
    fn new(object: *mut c_void) -> Self {
        // SAFETY: a COM object starts with a pointer to its functions.
        Self(object, unsafe { &**object.cast::<*const V>() })
    }

    fn unknown(&self) -> &UnknownVtbl {
        // SAFETY: every table of functions starts with those of `IUnknown`.
        unsafe { &**self.0.cast::<*const UnknownVtbl>() }
    }
}

impl<V> Drop for Held<V> {
    fn drop(&mut self) {
        // SAFETY: the reference this holds.
        unsafe { (self.unknown().release)(self.0) };
    }
}

fn offer(source: &Arc<Files>) -> (Held<DataVtbl>, Arc<Live>) {
    let live = Live::of_thread(0);
    let record: Vec<u16> = "{}".encode_utf16().collect();
    let object = data_object(&record, Arc::clone(source) as Arc<dyn OfferSource>, &live);
    (Held::new(object.unwrap()), live)
}

fn format(name: &str, lindex: i32, tymed: u32) -> FORMATETC {
    FORMATETC {
        cfFormat: u16::try_from(registered(name).unwrap()).unwrap(),
        ptd: null_mut(),
        dwAspect: 1,
        lindex,
        tymed,
    }
}

fn get(object: &Held<DataVtbl>, asked: &FORMATETC) -> Result<STGMEDIUM, HRESULT> {
    // SAFETY: all of `STGMEDIUM` may be zero.
    let mut medium: STGMEDIUM = unsafe { std::mem::zeroed() };
    // SAFETY: a live object, a format and a place for the medium.
    let result = unsafe { (object.1.get_data)(object.0, asked, &raw mut medium) };
    if result == S_OK {
        Ok(medium)
    } else {
        Err(result)
    }
}

fn block(object: &Held<DataVtbl>, name: &str) -> Result<Vec<u8>, HRESULT> {
    let mut medium = get(object, &format(name, -1, 1))?;
    // SAFETY: asked for global memory, which is what came.
    let bytes = unsafe {
        let global = medium.u.hGlobal;
        let start = GlobalLock(global).cast::<u8>();
        let bytes = std::slice::from_raw_parts(start, GlobalSize(global)).to_vec();
        GlobalUnlock(global);
        ReleaseStgMedium(&raw mut medium);
        bytes
    };
    Ok(bytes)
}

fn stream(object: &Held<DataVtbl>, index: i32) -> Result<Held<StreamVtbl>, HRESULT> {
    let medium = get(object, &format("FileContents", index, 4))?;
    // SAFETY: asked for a stream, which is what came, with a reference of ours.
    Ok(Held::new(unsafe { medium.u.pstm }))
}

fn read(stream: &Held<StreamVtbl>, length: usize) -> (HRESULT, Vec<u8>) {
    let mut buffer = vec![0; length];
    let mut count = 0;
    // SAFETY: a live stream, `length` bytes and a place for the count.
    let result = unsafe {
        (stream.1.read)(
            stream.0,
            buffer.as_mut_ptr().cast(),
            length as u32,
            &raw mut count,
        )
    };
    buffer.truncate(count as usize);
    (result, buffer)
}

fn seek(stream: &Held<StreamVtbl>, by: i64, origin: u32) -> (HRESULT, u64) {
    let mut now = 0;
    // SAFETY: a live stream and a place for the position.
    let result = unsafe { (stream.1.seek)(stream.0, by, origin, &raw mut now) };
    (result, now)
}

#[test]
fn gives_the_list_only_when_asked_and_once() {
    let source = files(&[(Some(3), "abc")]);
    let (object, _) = offer(&source);
    assert_eq!(
        block(&object, "Preferred DropEffect").unwrap()[..4],
        [1, 0, 0, 0]
    );
    assert!(
        block(&object, "fdash clipboard")
            .unwrap()
            .starts_with(&[b'{', 0, b'}', 0, 0, 0])
    );
    // SAFETY: a live object and a format.
    let has = |asked: FORMATETC| unsafe { (object.1.query_get_data)(object.0, &raw const asked) };
    assert_eq!(has(format("FileGroupDescriptorW", -1, 1)), S_OK);
    assert_eq!(has(format("FileContents", 1, 4)), S_OK);
    assert_eq!(has(format("FileContents", 1, 1)), DV_E_FORMATETC);
    assert_eq!(has(format("HTML Format", -1, 1)), DV_E_FORMATETC);
    assert_eq!(source.lists.load(std::sync::atomic::Ordering::SeqCst), 0);
    for _ in 0..2 {
        let list = block(&object, "FileGroupDescriptorW").unwrap();
        // SAFETY: the list starts with the count.
        assert_eq!(unsafe { read_unaligned(list.as_ptr().cast::<u32>()) }, 2);
        assert!(list.len() >= 4 + 2 * DESCRIPTOR_BYTES);
    }
    assert_eq!(source.lists.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(stream(&object, 0).err(), Some(DV_E_LINDEX));
    assert_eq!(stream(&object, 2).err(), Some(DV_E_LINDEX));
    assert_eq!(stream(&object, -1).err(), Some(DV_E_LINDEX));
}

#[test]
fn lists_again_after_a_list_that_failed() {
    let source = files(&[]);
    source.fails.store(1, std::sync::atomic::Ordering::SeqCst);
    let (object, _) = offer(&source);
    assert_eq!(block(&object, "FileGroupDescriptorW").err(), Some(E_FAIL));
    assert!(block(&object, "FileGroupDescriptorW").is_ok());
}

#[test]
fn names_its_formats() {
    let (object, _) = offer(&files(&[]));
    let mut enumeration = null_mut();
    // SAFETY: a live object and a place for the enumeration.
    let result = unsafe { (object.1.enum_format)(object.0, 1, &raw mut enumeration) };
    assert_eq!(result, S_OK);
    let _held: Held<UnknownVtbl> = Held::new(enumeration);
}

#[test]
fn streams_a_file_in_pieces_and_seeks() {
    let source = files(&[(Some(10), "0123456789")]);
    let (object, _) = offer(&source);
    let file = stream(&object, 1).unwrap();
    // SAFETY: all of `STATSTG` may be zero.
    let mut stat: STATSTG = unsafe { std::mem::zeroed() };
    // SAFETY: a live stream and a place for what it says.
    assert_eq!(unsafe { (file.1.stat)(file.0, &raw mut stat, 1) }, S_OK);
    assert_eq!(stat.cbSize, 10);
    assert_eq!(read(&file, 4), (S_OK, b"0123".to_vec()));
    // Another reader of the same place, which reads on its own.
    let mut copy = null_mut();
    // SAFETY: a live stream and a place for the copy.
    assert_eq!(unsafe { (file.1.clone)(file.0, &raw mut copy) }, S_OK);
    let copy: Held<StreamVtbl> = Held::new(copy);
    assert_eq!(read(&file, 100), (S_FALSE, b"456789".to_vec()));
    assert_eq!(read(&file, 4), (S_FALSE, Vec::new()));
    assert_eq!(read(&copy, 2), (S_OK, b"45".to_vec()));
    assert_eq!(seek(&file, -3, 2), (S_OK, 7));
    assert_eq!(read(&file, 2), (S_OK, b"78".to_vec()));
    assert_eq!(seek(&file, -8, 1), (S_OK, 1));
    assert_eq!(read(&file, 2), (S_OK, b"12".to_vec()));
    assert_eq!(seek(&file, -11, 2).0, STG_E_INVALIDFUNCTION);
    assert_eq!(seek(&file, 20, 0), (S_OK, 20));
    assert_eq!(read(&file, 2), (S_FALSE, Vec::new()));
    let opened = source.opened.lock().unwrap().clone();
    assert_eq!(opened, [(1, 0), (1, 4), (1, 7), (1, 1)]);
}

#[test]
fn never_takes_a_shorter_or_a_longer_file_for_whole() {
    let source = files(&[
        (Some(10), "01234"),
        (Some(3), "01234"),
        (None, "01234"),
        (Some(0), ""),
    ]);
    let (object, _) = offer(&source);
    let short = stream(&object, 1).unwrap();
    assert_eq!(read(&short, 4), (S_OK, b"0123".to_vec()));
    assert_eq!(read(&short, 100), (STG_E_READFAULT, Vec::new()));
    let long = stream(&object, 2).unwrap();
    assert_eq!(read(&long, 100).0, STG_E_READFAULT);
    let unknown = stream(&object, 3).unwrap();
    assert_eq!(read(&unknown, 100), (S_FALSE, b"01234".to_vec()));
    let empty = stream(&object, 4).unwrap();
    assert_eq!(read(&empty, 100), (S_FALSE, Vec::new()));
}

#[test]
fn keeps_the_source_until_the_last_stream_is_released() {
    let source = files(&[(Some(3), "abc")]);
    let (object, live) = offer(&source);
    let file = stream(&object, 1).unwrap();
    assert_eq!(live.objects(), 2);
    drop(object);
    assert_eq!(live.objects(), 1);
    assert!(
        live.data
            .load(std::sync::atomic::Ordering::SeqCst)
            .is_null()
    );
    assert_eq!(read(&file, 3), (S_OK, b"abc".to_vec()));
    drop(file);
    assert_eq!(live.objects(), 0);
    assert_eq!(Arc::strong_count(&source), 1);
}

#[test]
fn can_be_read_in_the_background_and_counts_that_interface_too() {
    let (object, live) = offer(&files(&[]));
    let mut other = null_mut();
    let query = |iid, out| {
        // SAFETY: a live object, an identifier and a place for a pointer.
        unsafe { (object.unknown().query_interface)(object.0, iid, out) }
    };
    assert_eq!(query(&IID_STREAM, &raw mut other), E_NOINTERFACE);
    assert!(other.is_null());
    assert_eq!(query(&IID_ASYNC_CAPABILITY, &raw mut other), S_OK);
    let background: Held<AsyncVtbl> = Held::new(other);
    let mut answer = 0;
    // SAFETY: a live interface and a place for the answer, in each call.
    unsafe {
        assert_eq!((background.1.get_mode)(background.0, &raw mut answer), S_OK);
        assert_eq!(answer, -1);
        (background.1.start)(background.0, null_mut());
        (background.1.in_operation)(background.0, &raw mut answer);
        assert_eq!(answer, -1);
        (background.1.end)(background.0, S_OK, null_mut(), 1);
        (background.1.in_operation)(background.0, &raw mut answer);
        assert_eq!(answer, 0);
    }
    drop(object);
    assert_eq!(live.objects(), 1);
    drop(background);
    assert_eq!(live.objects(), 0);
}
