//! The window the web view lives in: a child of the app's, so that it moves and hides with it and may have holes. What it
//! paints itself is never seen: GPUI's window has no picture for its children to paint into, only layers.

use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, HRGN, RGN_DIFF, SetWindowRgn,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, RegisterClassExW,
    SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WINDOW_EX_STYLE,
    WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
};
use windows::core::{Error, PCWSTR, Result, w};

use super::input;
use crate::Place;

const CLASS: PCWSTR = w!("FdashWebView");

#[derive(Debug)]
pub(super) struct Container {
    window: HWND,
    parent: HWND,
}

impl Container {
    pub fn new(parent: HWND, place: Place) -> Result<Self> {
        register()?;
        // SAFETY: the class is registered and the parent is a window of this thread; no pointer is kept.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                place.x,
                place.y,
                place.width,
                place.height,
                Some(parent),
                None,
                None,
                None,
            )
        }?;
        Ok(Self { window, parent })
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    pub fn place(&self, place: Place) -> Result<()> {
        // SAFETY: our window.
        unsafe {
            SetWindowPos(
                self.window,
                None,
                place.x,
                place.y,
                place.width,
                place.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
    }

    pub fn show(&self, is_shown: bool) {
        // SAFETY: our window. What is returned says whether it was seen before.
        let _ = unsafe { ShowWindow(self.window, if is_shown { SW_SHOWNA } else { SW_HIDE }) };
    }

    pub fn enable(&self, is_enabled: bool) {
        // SAFETY: our window. Windows gives the mouse of a disabled window to its parent.
        let _ = unsafe { EnableWindow(self.window, is_enabled) };
    }

    /// Leaves `holes` out, from the corner of this window: there the app's drawing is seen and gets the mouse.
    pub fn cut(&self, holes: &[Place]) {
        // SAFETY: the regions are made and deleted here, but for the one the window takes over with `SetWindowRgn`.
        unsafe {
            if holes.is_empty() {
                SetWindowRgn(self.window, None, true);
                return;
            }
            let mut client = RECT::default();
            let _ = GetClientRect(self.window, &raw mut client);
            let region = region_without(client.right, client.bottom, holes);
            if SetWindowRgn(self.window, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
            }
        }
    }

    /// Gives the keyboard back to the app's window.
    pub fn focus_parent(&self) -> Result<()> {
        // SAFETY: the parent is a window of this thread.
        unsafe { SetFocus(Some(self.parent)) }.map(|_| ())
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        // SAFETY: our window. It fails when the parent is gone, and with it this one.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// All of an area but the holes. The caller deletes it or gives it away.
fn region_without(width: i32, height: i32, holes: &[Place]) -> HRGN {
    // SAFETY: plain calls; each hole is deleted here.
    unsafe {
        let region = CreateRectRgn(0, 0, width, height);
        for hole in holes {
            let hole = CreateRectRgn(
                hole.x,
                hole.y,
                hole.x.saturating_add(hole.width),
                hole.y.saturating_add(hole.height),
            );
            CombineRgn(Some(region), Some(region), Some(hole), RGN_DIFF);
            let _ = DeleteObject(hole.into());
        }
        region
    }
}

fn register() -> Result<()> {
    static CLASS_ID: OnceLock<Option<u16>> = OnceLock::new();
    let id = CLASS_ID.get_or_init(|| {
        // SAFETY: the name of the class and the procedure live as long as the program.
        let id = unsafe {
            let class = WNDCLASSEXW {
                cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).ok()?,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(None).ok()?.into(),
                lpszClassName: CLASS,
                ..WNDCLASSEXW::default()
            };
            RegisterClassExW(&raw const class)
        };
        (id != 0).then_some(id)
    });
    id.map(|_| ()).ok_or_else(Error::from_thread)
}

/// # Safety
///
/// Windows calls it for the windows of [`CLASS`] only.
unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    if let Some(result) = input::forward(window, message, wide, long) {
        return result;
    }
    // SAFETY: the arguments are passed on as they came.
    unsafe { DefWindowProcW(window, message, wide, long) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::PtInRegion;

    #[test]
    fn holes_are_left_out_also_where_they_overlap_or_reach_past_the_edge() {
        let hole = |x, y, width, height| Place {
            x,
            y,
            width,
            height,
        };
        let region = region_without(100, 80, &[hole(10, 10, 20, 20), hole(20, 20, 200, 20)]);
        // SAFETY: the region is ours and deleted once.
        let is_in = |x, y| unsafe { PtInRegion(region, x, y) }.as_bool();
        assert!(is_in(0, 0) && is_in(9, 10) && is_in(30, 19) && is_in(99, 40));
        assert!(!is_in(10, 10) && !is_in(25, 25) && !is_in(99, 39));
        assert!(!is_in(100, 0) && !is_in(120, 30));
        // SAFETY: as above.
        let _ = unsafe { DeleteObject(region.into()) };
    }
}
