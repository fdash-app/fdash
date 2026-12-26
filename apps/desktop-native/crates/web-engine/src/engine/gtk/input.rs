//! What the user does, as events of GDK that were never on a screen.

use fdash_web_engine::{Modifiers, Pointer, PointerKind};
use glib::translate::{IntoGlib as _, ToGlibPtr as _};
use gtk::gdk::{self, EventType, ModifierType, ffi};
use gtk::prelude::*;
use webkit2gtk::WebView;

fn held(modifiers: Modifiers, is_left: bool) -> u32 {
    let mut held = ModifierType::empty();
    for (is_on, flag) in [
        (modifiers.ctrl, ModifierType::CONTROL_MASK),
        (modifiers.alt, ModifierType::MOD1_MASK),
        (modifiers.shift, ModifierType::SHIFT_MASK),
        (modifiers.meta, ModifierType::META_MASK),
        (is_left, ModifierType::BUTTON1_MASK),
    ] {
        held.set(flag, is_on);
    }
    held.into_glib()
}

/// Milliseconds of the clock that never goes back.
fn now() -> u32 {
    u32::try_from((glib::monotonic_time() / 1000) & 0xffff_ffff).unwrap_or(0)
}

/// Makes an event of the window of the page and gives it to the page, without a compositor in between.
fn send<T: gdk::FromEvent>(web: &WebView, kind: EventType, fill: impl FnOnce(&mut T)) {
    let mut event = gdk::Event::new(kind);
    let seat = gdk::Display::default().and_then(|display| display.default_seat());
    let is_key = matches!(kind, EventType::KeyPress | EventType::KeyRelease);
    let device = seat.and_then(|seat| {
        if is_key {
            seat.keyboard()
        } else {
            seat.pointer()
        }
    });
    event.set_device(device.as_ref());
    let window: *mut ffi::GdkWindow = web.window().to_glib_full();
    // The event owns this reference and gives it back.
    AsMut::<ffi::GdkEventAny>::as_mut(&mut event).window = window;
    if let Some(event) = event.downcast_mut::<T>() {
        fill(event);
    }
    web.event(&event);
}

pub fn focus(web: &WebView, has_focus: bool) {
    send::<gdk::EventFocus>(web, EventType::FocusChange, |event| {
        event.as_mut().in_ = has_focus.into();
    });
}

pub fn pointer(web: &WebView, pointer: &Pointer, scale: f64) {
    let (x, y) = (pointer.x * scale, pointer.y * scale);
    let state = held(pointer.modifiers, pointer.is_held);
    let pressed = |kind, button| {
        send::<gdk::EventButton>(web, kind, |event| {
            let event = event.as_mut();
            (event.time, event.x, event.y) = (now(), x, y);
            (event.x_root, event.y_root) = (x, y);
            (event.state, event.button) = (state, button);
        });
    };
    match pointer.kind {
        PointerKind::Move => send::<gdk::EventMotion>(web, EventType::MotionNotify, |event| {
            let event = event.as_mut();
            (event.time, event.x, event.y) = (now(), x, y);
            (event.x_root, event.y_root, event.state) = (x, y, state);
        }),
        PointerKind::Leave => send::<gdk::EventCrossing>(web, EventType::LeaveNotify, |event| {
            let event = event.as_mut();
            (event.time, event.x, event.y, event.state) = (now(), x, y, state);
        }),
        PointerKind::Down(button, _) => pressed(EventType::ButtonPress, button),
        PointerKind::Up(button) => pressed(EventType::ButtonRelease, button),
    }
}

/// GDK counts in steps of the wheel, and WebKit makes 40 pixels of each.
const STEP: f64 = 40.0;

pub fn scroll(
    web: &WebView,
    (dx, dy, x, y, modifiers): (f64, f64, f64, f64, Modifiers),
    scale: f64,
) {
    send::<gdk::EventScroll>(web, EventType::Scroll, |event| {
        let event = event.as_mut();
        event.direction = ffi::GDK_SCROLL_SMOOTH;
        // Down is negative in GPUI and positive in GDK.
        (event.delta_x, event.delta_y) = (-dx / STEP, -dy / STEP);
        (event.time, event.x, event.y) = (now(), x * scale, y * scale);
        event.state = held(modifiers, false);
    });
}

pub fn key(web: &WebView, (is_down, sign, code, modifiers): (bool, u32, u32, Modifiers)) {
    let kind = if is_down {
        EventType::KeyPress
    } else {
        EventType::KeyRelease
    };
    send::<gdk::EventKey>(web, kind, |event| {
        let event = event.as_mut();
        (event.time, event.keyval, event.state) = (now(), sign, held(modifiers, false));
        event.hardware_keycode = u16::try_from(code).unwrap_or(0);
    });
}

/// A text of an input method, sign by sign.
pub fn text(web: &WebView, text: &str) {
    for sign in text.chars().map(u32::from) {
        let sign = if sign < 0x100 {
            sign
        } else {
            sign | 0x0100_0000
        };
        key(web, (true, sign, 0, Modifiers::default()));
        key(web, (false, sign, 0, Modifiers::default()));
    }
}
