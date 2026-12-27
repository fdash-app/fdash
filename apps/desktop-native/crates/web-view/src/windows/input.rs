//! The mouse, touch and pen of a page that has no window: what our container window gets is handed to the browser as it
//! came. Keys need nothing: the browser takes the keyboard itself once the page has the focus.

use std::cell::RefCell;

use webview2_com::CursorChangedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_POINTER_EVENT_KIND,
    ICoreWebView2CompositionController, ICoreWebView2Controller, ICoreWebView2Environment,
    ICoreWebView2Environment3, ICoreWebView2PointerInfo,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Input::Pointer::{
    GetPointerDeviceRects, GetPointerInfo, GetPointerPenInfo, GetPointerTouchInfo, POINTER_INFO,
    POINTER_PEN_INFO, POINTER_TOUCH_INFO,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HCURSOR, HTCLIENT, PT_PEN, PT_TOUCH, SetCursor, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_POINTERACTIVATE, WM_POINTERDOWN, WM_POINTERENTER, WM_POINTERLEAVE,
    WM_POINTERUP, WM_POINTERUPDATE, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR,
    WM_XBUTTONDBLCLK, WM_XBUTTONDOWN, WM_XBUTTONUP, WindowFromPoint,
};
use windows::core::{Interface as _, Result};

#[derive(Clone)]
struct Page {
    window: isize,
    controller: ICoreWebView2Controller,
    layer: ICoreWebView2CompositionController,
    environment: ICoreWebView2Environment3,
}

thread_local! {
    /// The pages without a window, by their containers. Windows of a thread get their messages there.
    static PAGES: RefCell<Vec<Page>> = const { RefCell::new(Vec::new()) };
}

/// Buttons in the first word of a message of the mouse: left, right, middle and the two at the side.
const BUTTONS: usize = 0x73;

pub(super) fn listen(
    window: HWND,
    environment: &ICoreWebView2Environment,
    controller: &ICoreWebView2Controller,
) -> Result<()> {
    let layer: ICoreWebView2CompositionController = controller.cast()?;
    let mut token = 0;
    let changed = CursorChangedEventHandler::create(Box::new(move |layer, _| {
        // The mouse may be over the app by now.
        if let Some(layer) = layer.filter(|_| has_mouse(window)) {
            point_with(&layer)?;
        }
        Ok(())
    }));
    // SAFETY: a plain call.
    unsafe { layer.add_CursorChanged(&changed, &raw mut token) }?;
    let page = Page {
        window: window.0.expose_provenance().cast_signed(),
        controller: controller.clone(),
        layer,
        environment: environment.cast()?,
    };
    PAGES.with_borrow_mut(|pages| pages.push(page));
    Ok(())
}

pub(super) fn forget(window: HWND) {
    let window = window.0.expose_provenance().cast_signed();
    PAGES.with_borrow_mut(|pages| pages.retain(|page| page.window != window));
}

/// Hands a message to the page of the container. Nothing when it is not for a page without a window.
pub(super) fn forward(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> Option<LRESULT> {
    let is_ours = matches!(
        message,
        WM_SETCURSOR | WM_MOUSELEAVE | WM_MOUSEMOVE..=WM_MOUSEHWHEEL | WM_POINTERUPDATE..=WM_POINTERACTIVATE
    );
    let number = window.0.expose_provenance().cast_signed();
    // Copied out: the calls below can come back here.
    let page = is_ours.then(|| {
        PAGES.with_borrow(|pages| pages.iter().find(|page| page.window == number).cloned())
    })??;
    let is_taken = match message {
        WM_SETCURSOR => (low(long.0) == HTCLIENT).then(|| point_with(&page.layer)),
        WM_POINTERUPDATE | WM_POINTERDOWN | WM_POINTERUP | WM_POINTERENTER | WM_POINTERLEAVE
        | WM_POINTERACTIVATE => page.touch(window, message, wide),
        _ => page.mouse(window, message, wide, long),
    }?;
    // An error means that the browser is gone, which it tells by itself.
    let _ = is_taken;
    let is_answered = matches!(message, WM_SETCURSOR | WM_XBUTTONDOWN | WM_XBUTTONUP);
    Some(LRESULT(isize::from(is_answered)))
}

impl Page {
    fn mouse(&self, window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> Option<Result<()>> {
        // The numbers of the browser's events are those of the messages.
        let mut kind = COREWEBVIEW2_MOUSE_EVENT_KIND(i32::try_from(message).ok()?);
        let mut keys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(i32::try_from(wide.0 & 0xffff).ok()?);
        let mut at = POINT {
            x: signed(long.0),
            y: signed(long.0 >> 16),
        };
        let mut data = 0;
        match message {
            WM_MOUSEMOVE => watch_leaving(window),
            WM_MOUSELEAVE => {
                kind = COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE;
                keys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE;
                at = POINT::default();
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                data = signed((wide.0 >> 16).cast_signed()).cast_unsigned();
                // The wheel tells a place on the screen.
                // SAFETY: our window, and a place of ours.
                let _ = unsafe { ScreenToClient(window, &raw mut at) };
            }
            WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK => {
                data = u32::try_from(wide.0 >> 16 & 0xffff).ok()?;
            }
            _ => {}
        }
        match message {
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
            | WM_LBUTTONDBLCLK | WM_RBUTTONDBLCLK | WM_MBUTTONDBLCLK | WM_XBUTTONDBLCLK => {
                // A selection goes on outside of the page while a button is held.
                // SAFETY: our window.
                unsafe {
                    SetCapture(window);
                    let _ = self
                        .controller
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP if wide.0 & BUTTONS == 0 => {
                // SAFETY: a plain call.
                let _ = unsafe { ReleaseCapture() };
            }
            _ => {}
        }
        // SAFETY: a plain call.
        Some(unsafe { self.layer.SendMouseInput(kind, keys, data, at) })
    }

    /// Touch and pen. The mouse comes by its own messages, so its pointer is left to Windows.
    fn touch(&self, window: HWND, message: u32, wide: WPARAM) -> Option<Result<()>> {
        let id = u32::try_from(wide.0 & 0xffff).ok()?;
        let mut pointer = POINTER_INFO::default();
        // SAFETY: written to a place of ours.
        unsafe { GetPointerInfo(id, &raw mut pointer) }.ok()?;
        let kind = COREWEBVIEW2_POINTER_EVENT_KIND(i32::try_from(message).ok()?);
        let send = || {
            // SAFETY: plain calls; the values are written to places of ours before they are read.
            unsafe {
                let info = self.environment.CreateCoreWebView2PointerInfo()?;
                if pointer.pointerType == PT_TOUCH {
                    let mut touch = POINTER_TOUCH_INFO::default();
                    GetPointerTouchInfo(id, &raw mut touch)?;
                    touched(&info, window, &touch)?;
                } else {
                    let mut pen = POINTER_PEN_INFO::default();
                    GetPointerPenInfo(id, &raw mut pen)?;
                    drawn(&info, &pen)?;
                }
                describe(&info, window, &pointer)?;
                self.layer.SendPointerInput(kind, &info)
            }
        };
        (pointer.pointerType == PT_TOUCH || pointer.pointerType == PT_PEN).then(send)
    }
}

/// What touch and pen have in common.
fn describe(info: &ICoreWebView2PointerInfo, window: HWND, pointer: &POINTER_INFO) -> Result<()> {
    let (mut device, mut display) = (RECT::default(), RECT::default());
    // SAFETY: plain calls; the rectangles are ours.
    unsafe {
        GetPointerDeviceRects(pointer.sourceDevice, &raw mut device, &raw mut display)?;
        info.SetPointerKind(pointer.pointerType.0.cast_unsigned())?;
        info.SetPointerId(pointer.pointerId)?;
        info.SetFrameId(pointer.frameId)?;
        info.SetPointerFlags(pointer.pointerFlags.0)?;
        info.SetPointerDeviceRect(device)?;
        info.SetDisplayRect(display)?;
        info.SetPixelLocation(inside(window, pointer.ptPixelLocation))?;
        info.SetHimetricLocation(pointer.ptHimetricLocation)?;
        info.SetPixelLocationRaw(inside(window, pointer.ptPixelLocationRaw))?;
        info.SetHimetricLocationRaw(pointer.ptHimetricLocationRaw)?;
        info.SetTime(pointer.dwTime)?;
        info.SetHistoryCount(pointer.historyCount)?;
        info.SetInputData(pointer.InputData)?;
        info.SetKeyStates(pointer.dwKeyStates)?;
        info.SetPerformanceCount(pointer.PerformanceCount)?;
        info.SetButtonChangeKind(pointer.ButtonChangeType.0)
    }
}

fn touched(
    info: &ICoreWebView2PointerInfo,
    window: HWND,
    touch: &POINTER_TOUCH_INFO,
) -> Result<()> {
    let area = |area: RECT| {
        let from = inside(
            window,
            POINT {
                x: area.left,
                y: area.top,
            },
        );
        RECT {
            left: from.x,
            top: from.y,
            right: from.x + area.right - area.left,
            bottom: from.y + area.bottom - area.top,
        }
    };
    // SAFETY: plain calls.
    unsafe {
        info.SetTouchFlags(touch.touchFlags)?;
        info.SetTouchMask(touch.touchMask)?;
        info.SetTouchContact(area(touch.rcContact))?;
        info.SetTouchContactRaw(area(touch.rcContactRaw))?;
        info.SetTouchOrientation(touch.orientation)?;
        info.SetTouchPressure(touch.pressure)
    }
}

fn drawn(info: &ICoreWebView2PointerInfo, pen: &POINTER_PEN_INFO) -> Result<()> {
    // SAFETY: plain calls.
    unsafe {
        info.SetPenFlags(pen.penFlags)?;
        info.SetPenMask(pen.penMask)?;
        info.SetPenPressure(pen.pressure)?;
        info.SetPenRotation(pen.rotation)?;
        info.SetPenTiltX(pen.tiltX)?;
        info.SetPenTiltY(pen.tiltY)
    }
}

/// A place on the screen, from the corner of the window.
fn inside(window: HWND, mut at: POINT) -> POINT {
    // SAFETY: our window, and a place of ours.
    let _ = unsafe { ScreenToClient(window, &raw mut at) };
    at
}

fn has_mouse(window: HWND) -> bool {
    let mut at = POINT::default();
    // SAFETY: written to a place of ours.
    unsafe { GetCursorPos(&raw mut at).is_ok() && WindowFromPoint(at) == window }
}

/// Shows the cursor that the page wants.
fn point_with(layer: &ICoreWebView2CompositionController) -> Result<()> {
    let mut cursor = HCURSOR::default();
    // SAFETY: written to a place of ours; the browser owns the cursor.
    unsafe {
        layer.Cursor(&raw mut cursor)?;
        SetCursor(Some(cursor));
    }
    Ok(())
}

/// Windows tells once that the mouse left, and only when asked.
fn watch_leaving(window: HWND) {
    let mut ask = TRACKMOUSEEVENT {
        cbSize: u32::try_from(size_of::<TRACKMOUSEEVENT>()).unwrap_or_default(),
        dwFlags: TME_LEAVE,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: our window, and what is asked is ours.
    let _ = unsafe { TrackMouseEvent(&raw mut ask) };
}

/// The low word as a number with a sign.
#[expect(clippy::cast_possible_truncation, reason = "the low word is meant")]
fn signed(value: isize) -> i32 {
    i32::from(value as i16)
}

fn low(value: isize) -> u32 {
    u32::try_from(value & 0xffff).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_left_of_and_above_the_window_is_negative() {
        // While a button is held the mouse is told outside of the window too.
        let message: isize = 0xfff6_ffec;
        assert_eq!((signed(message), signed(message >> 16)), (-20, -10));
        assert_eq!(low(message), 0xffec);
    }

    #[test]
    fn messages_of_a_window_without_a_page_stay_with_windows() {
        let window = HWND::default();
        for message in [WM_MOUSEMOVE, WM_SETCURSOR, WM_POINTERDOWN] {
            assert!(forward(window, message, WPARAM(0), LPARAM(0)).is_none());
        }
    }
}
