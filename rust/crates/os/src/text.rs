//! Text in the code page of the system, as old files of Windows hold it.

/// The bytes as the system's ANSI code page reads them; none for bytes it cannot read and for no bytes. Only Windows
/// has such a code page.
#[cfg(windows)]
pub fn ansi_text(bytes: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{CP_ACP, MB_ERR_INVALID_CHARS, MultiByteToWideChar};

    let length = i32::try_from(bytes.len())
        .ok()
        .filter(|length| *length > 0)?;
    // No code page makes more units of text than it was given bytes.
    let mut units = vec![0; bytes.len()];
    // SAFETY: both buffers are as long as the lengths say.
    let written = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            length,
            units.as_mut_ptr(),
            length,
        )
    };
    let written = usize::try_from(written)
        .ok()
        .filter(|written| *written > 0)?;
    String::from_utf16(units.get(..written)?).ok()
}

/// The bytes as the system's ANSI code page reads them: this system has none.
#[cfg(not(windows))]
pub fn ansi_text(_bytes: &[u8]) -> Option<String> {
    None
}
