//! What the system already knows about the drive behind a letter, without looking at its disk (ADR-0066).
//!
//! Every handle here is opened with no access, which needs no administrator, mounts no file system and wakes no
//! disk; it is closed before the call returns, so it never stands in the way of ejecting.

use std::ffi::OsStr;
use std::mem;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::{
    BusTypeMmc, BusTypeSd, BusTypeUsb, CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GetDriveTypeW, GetVolumeNameForVolumeMountPointW, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    IOCTL_STORAGE_CHECK_VERIFY2, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
    STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY, StorageDeviceProperty,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

use crate::process::succeeded;

/// What Windows calls the drive behind a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveType {
    /// A disk that stays, unless its bus says otherwise ([`is_external_bus`]).
    Fixed,
    /// A stick, a card reader or a floppy.
    Removable,
    /// A network drive, an optical drive, a disk in memory or none at all.
    Other,
}

/// Asks the system alone.
pub fn drive_type(letter: char) -> DriveType {
    let path = wide(&format!("{letter}:\\"));
    // SAFETY: the path ends with 0.
    match unsafe { GetDriveTypeW(path.as_ptr()) } {
        DRIVE_FIXED => DriveType::Fixed,
        DRIVE_REMOVABLE => DriveType::Removable,
        _ => DriveType::Other,
    }
}

/// The name of the volume behind a letter (`\\?\Volume{…}\`), as the system remembers it: it tells one volume from
/// the next at the same letter.
pub fn volume_id(letter: char) -> Option<String> {
    let path = wide(&format!("{letter}:\\"));
    let mut name = [0_u16; 64];
    // SAFETY: the path ends with 0; the buffer is as long as the call is told.
    let asked = succeeded(unsafe {
        GetVolumeNameForVolumeMountPointW(path.as_ptr(), name.as_mut_ptr(), 64)
    });
    asked.ok()?;
    let name = name.split(|unit| *unit == 0).next()?;
    Some(String::from_utf16_lossy(name))
}

/// Whether the disk behind the letter is on USB or is an SD or MMC card. An external disk is `Fixed` to Windows.
pub fn is_external_bus(letter: char) -> bool {
    let Some(device) = open_device(letter) else {
        return false;
    };
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    // SAFETY: a structure of integers and arrays of them; all zeros is a value.
    let mut found: STORAGE_DEVICE_DESCRIPTOR = unsafe { mem::zeroed() };
    let mut written = 0;
    // SAFETY: the handle is open; both structures live until the call returns, with their sizes.
    let asked = succeeded(unsafe {
        DeviceIoControl(
            device.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const query).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>().try_into().unwrap_or(0),
            (&raw mut found).cast(),
            size_of::<STORAGE_DEVICE_DESCRIPTOR>()
                .try_into()
                .unwrap_or(0),
            &raw mut written,
            ptr::null_mut(),
        )
    });
    asked.is_ok() && [BusTypeUsb, BusTypeSd, BusTypeMmc].contains(&found.BusType)
}

/// A number that changes when another medium is in the drive, or none any more: the count of changes, or the error
/// that says there is no medium. It asks the driver, which does not spin a disk up for it.
pub fn media_state(letter: char) -> u64 {
    let Some(device) = open_device(letter) else {
        return u64::MAX;
    };
    let mut changes = 0_u32;
    let mut written = 0;
    // SAFETY: the handle is open; the output is a number that lives until the call returns, with its size.
    let asked = succeeded(unsafe {
        DeviceIoControl(
            device.as_raw_handle(),
            IOCTL_STORAGE_CHECK_VERIFY2,
            ptr::null(),
            0,
            (&raw mut changes).cast(),
            size_of::<u32>().try_into().unwrap_or(0),
            &raw mut written,
            ptr::null_mut(),
        )
    });
    match asked {
        Ok(()) => u64::from(changes),
        // Above every count.
        Err(error) => 1 << 32 | u64::from(error.raw_os_error().unwrap_or(0).cast_unsigned()),
    }
}

/// The volume behind a letter, opened for nothing.
fn open_device(letter: char) -> Option<OwnedHandle> {
    let path = wide(&format!(r"\\.\{letter}:"));
    // SAFETY: the path ends with 0; no security attributes and no template.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: the handle is new and owned by nobody else.
    Some(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::{DriveType, drive_type, volume_id};

    /// Only the drive that holds this build is asked, and only what the system knows of it.
    #[test]
    fn the_drive_of_this_build_is_a_disk_with_a_volume() {
        let letter = env!("CARGO_MANIFEST_DIR")
            .chars()
            .next()
            .unwrap_or_default();
        assert_ne!(drive_type(letter), DriveType::Other);
        assert!(volume_id(letter).is_some_and(|name| name.starts_with(r"\\?\Volume{")));
    }
}
