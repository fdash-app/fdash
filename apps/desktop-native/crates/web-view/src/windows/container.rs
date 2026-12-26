//! The window the web view lives in: a child of the app's, so that it moves and hides with it, may have holes and shows
//! the background of the theme before the browser draws.

use std::sync::OnceLock;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateSolidBrush, DeleteObject, FillRect, HDC, HRGN, InvalidateRect,
    RGN_DIFF, SetWindowRgn,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClientRect,
    GetWindowLongPtrW, RegisterClassExW, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WM_ERASEBKGND, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
};
use windows::core::{Error, PCWSTR, Result, w};

use crate::Place;
use crate::rules::color_number;

const CLASS: PCWSTR = w!("FdashWebView");

#[derive(Debug)]
pub(super) struct Container {
    window: HWND,
    parent: HWND,
}

impl Container {
    pub fn new(parent: HWND, place: Place, background: [u8; 3]) -> Result<Self> {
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
        let container = Self { window, parent };
        container.color(background);
        Ok(container)
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    pub fn color(&self, color: [u8; 3]) {
        let color = color_number(color) as isize;
        // SAFETY: our window; the number is a colour and never read as a pointer.
        unsafe {
            SetWindowLongPtrW(self.window, GWLP_USERDATA, color);
            let _ = InvalidateRect(Some(self.window), None, true);
        }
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
    if message == WM_ERASEBKGND {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "24 bits of colour"
        )]
        // SAFETY: for this message `wide` is the context to paint in; the brush is made and deleted here.
        unsafe {
            let color = COLORREF(GetWindowLongPtrW(window, GWLP_USERDATA) as u32);
            let mut client = RECT::default();
            let _ = GetClientRect(window, &raw mut client);
            let brush = CreateSolidBrush(color);
            FillRect(
                HDC(std::ptr::with_exposed_provenance_mut(wide.0)),
                &raw const client,
                brush,
            );
            let _ = DeleteObject(brush.into());
        }
        return LRESULT(1);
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
