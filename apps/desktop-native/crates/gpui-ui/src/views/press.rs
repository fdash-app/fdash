//! A press on a row: the right button marks it at once, or opens its menu when it is held.

use std::time::Duration;

use fdash_app_model::{Event, PointerButton, RowPress};
use gpui::{Context, Window};

use super::Root;

/// How long the right button is held for the menu instead of a mark.
const HOLD: Duration = Duration::from_millis(500);

impl Root {
    pub(super) fn row_pressed(&mut self, press: RowPress, window: &Window, cx: &mut Context<Self>) {
        self.pointer = Some(window.mouse_position());
        if press.button != PointerButton::Secondary || press.ctrl {
            return self.send(Event::Row(press), cx);
        }
        let hold = cx.spawn(async move |root, cx| {
            cx.background_executor().timer(HOLD).await;
            // The window may be closed by then.
            let _ = root.update(cx, |root, cx| {
                root.held = None;
                root.send(
                    Event::Row(RowPress {
                        is_held: true,
                        ..press
                    }),
                    cx,
                );
            });
        });
        self.held = Some((press, hold));
    }

    pub(super) fn right_released(&mut self, cx: &mut Context<Self>) {
        if let Some((press, _)) = self.held.take() {
            self.send(Event::Row(press), cx);
        }
    }
}
