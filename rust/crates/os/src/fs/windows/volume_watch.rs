//! Being told by Windows that a volume came or went (ADR-0066): no window, no service and no handle on any disk.

use std::ffi::c_void;
use std::{fmt, io, mem, ptr};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_NOTIFY_ACTION, CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL,
    CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER,
    CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CM_Register_Notification, CM_Unregister_Notification,
    CR_SUCCESS, HCMNOTIFICATION,
};
use windows_sys::Win32::System::Ioctl::GUID_DEVINTERFACE_VOLUME;

/// What is called; behind one more box, as the system hands on a thin pointer.
type Told = Box<dyn Fn() + Send + Sync>;

/// A registration for the arrival and removal of volumes; it ends when dropped.
pub struct VolumeWatch {
    registration: HCMNOTIFICATION,
    /// Owned by this; the callbacks read it until the registration has ended.
    told: *mut Told,
}

// SAFETY: the handle may be used from any thread, and what `told` points at is `Send` and `Sync`.
unsafe impl Send for VolumeWatch {}
// SAFETY: nothing is done through a shared reference.
unsafe impl Sync for VolumeWatch {}

impl fmt::Debug for VolumeWatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VolumeWatch")
            .finish_non_exhaustive()
    }
}

/// Calls `told` on a thread of the system whenever a volume came or went. It must return at once and may not
/// drop this watch: the end of a registration waits for the calls that run.
pub fn watch_volumes(told: impl Fn() + Send + Sync + 'static) -> io::Result<VolumeWatch> {
    // SAFETY: a structure of integers and a union of such; all zeros is a value.
    let mut filter: CM_NOTIFY_FILTER = unsafe { mem::zeroed() };
    filter.cbSize = size_of::<CM_NOTIFY_FILTER>().try_into().unwrap_or(0);
    filter.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE;
    filter.u.DeviceInterface.ClassGuid = GUID_DEVINTERFACE_VOLUME;
    let told: *mut Told = Box::into_raw(Box::new(Box::new(told)));
    let mut registration: HCMNOTIFICATION = ptr::null_mut();
    // SAFETY: the filter lives until the call returns; `told` lives until the registration has ended.
    let answer = unsafe {
        CM_Register_Notification(
            &raw const filter,
            told.cast_const().cast(),
            Some(arrived_or_left),
            &raw mut registration,
        )
    };
    if answer != CR_SUCCESS {
        // SAFETY: nothing was registered, so nothing else has the pointer.
        drop(unsafe { Box::from_raw(told) });
        return Err(io::Error::other(format!(
            "CM_Register_Notification answered {answer}"
        )));
    }
    Ok(VolumeWatch { registration, told })
}

/// Only passes on that something happened.
unsafe extern "system" fn arrived_or_left(
    _registration: HCMNOTIFICATION,
    context: *const c_void,
    action: CM_NOTIFY_ACTION,
    _data: *const CM_NOTIFY_EVENT_DATA,
    _size: u32,
) -> u32 {
    if action == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL
        || action == CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL
    {
        // SAFETY: the context is the `Told` of the registration, which outlives its calls.
        let told = unsafe { &*context.cast::<Told>() };
        told();
    }
    // ERROR_SUCCESS: the only answer for these.
    0
}

impl Drop for VolumeWatch {
    fn drop(&mut self) {
        // SAFETY: the handle is of a registration that has not ended; this is no callback.
        let answer = unsafe { CM_Unregister_Notification(self.registration) };
        if answer == CR_SUCCESS {
            // SAFETY: no call runs any more and none will come.
            drop(unsafe { Box::from_raw(self.told) });
        }
        // Else it stays: a call may still come.
    }
}

#[cfg(test)]
mod tests {
    use super::watch_volumes;

    /// The system is only asked to tell; no disk is touched.
    #[test]
    fn registers_and_ends() {
        let watch = watch_volumes(|| ()).unwrap();
        drop(watch);
    }
}
