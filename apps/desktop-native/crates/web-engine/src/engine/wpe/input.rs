//! What the user does, as events of WPE.

use fdash_web_engine::{Modifiers, Pointer, PointerKind};
use wpe_platform::{Event, EventType, InputSource, Modifiers as Held, View, ViewExt as _};

fn held(modifiers: Modifiers, is_left: bool) -> Held {
    let mut held = Held::empty();
    for (is_on, flag) in [
        (modifiers.ctrl, Held::KEYBOARD_CONTROL),
        (modifiers.alt, Held::KEYBOARD_ALT),
        (modifiers.shift, Held::KEYBOARD_SHIFT),
        (modifiers.meta, Held::KEYBOARD_META),
        (is_left, Held::POINTER_BUTTON1),
    ] {
        held.set(flag, is_on);
    }
    held
}

/// Milliseconds of the clock that never goes back.
fn now() -> u32 {
    u32::try_from((glib::monotonic_time() / 1000) & 0xffff_ffff).unwrap_or(0)
}

pub fn pointer(view: &View, pointer: &Pointer) {
    let (x, y) = (pointer.x, pointer.y);
    let held = held(pointer.modifiers, pointer.is_held);
    let mouse = InputSource::Mouse;
    let event = match pointer.kind {
        PointerKind::Move => Event::pointer_move_new(
            EventType::PointerMove,
            view,
            mouse,
            now(),
            held,
            x,
            y,
            0.0,
            0.0,
        ),
        PointerKind::Leave => Event::pointer_move_new(
            EventType::PointerLeave,
            view,
            mouse,
            now(),
            held,
            x,
            y,
            0.0,
            0.0,
        ),
        PointerKind::Down(button, count) => Event::pointer_button_new(
            EventType::PointerDown,
            view,
            mouse,
            now(),
            held,
            button,
            x,
            y,
            count,
        ),
        PointerKind::Up(button) => Event::pointer_button_new(
            EventType::PointerUp,
            view,
            mouse,
            now(),
            held,
            button,
            x,
            y,
            0,
        ),
    };
    view.event(&event);
}

pub fn scroll(view: &View, (dx, dy, x, y, modifiers): (f64, f64, f64, f64, Modifiers)) {
    let held = held(modifiers, false);
    view.event(&Event::scroll_new(
        view,
        InputSource::Mouse,
        now(),
        held,
        dx,
        dy,
        true,
        false,
        x,
        y,
    ));
}

pub fn key(view: &View, (is_down, sign, code, modifiers): (bool, u32, u32, Modifiers)) {
    let kind = if is_down {
        EventType::KeyboardKeyDown
    } else {
        EventType::KeyboardKeyUp
    };
    let held = held(modifiers, false);
    view.event(&Event::keyboard_new(
        kind,
        view,
        InputSource::Keyboard,
        now(),
        held,
        code,
        sign,
    ));
}
