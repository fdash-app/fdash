//! Linux: the page has no window, so the app gives it the mouse, the wheel, the keys and what input methods make.

use fdash_web_view::{Modifiers, Pointer, PointerKind};
use gpui::{
    Bounds, Context, CursorStyle, ElementInputHandler, Entity, EntityInputHandler, Hitbox,
    HitboxBehavior, InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, ScrollDelta,
    ScrollEvent, Styled as _, UTF16Selection, Window, canvas, div, point, px, size,
};

use super::{FromWeb, WebArea};
use fdash_web_view::Leaving;

/// A step of the wheel that comes as lines, in pixels.
const LINE: f32 = 40.0;

impl WebArea {
    /// The picture of the page and what takes the input for it.
    pub(super) fn over_the_page(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        self.view.as_ref()?;
        let area = cx.entity();
        let page = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                area.update(cx, |own, cx| {
                    own.own.scale = window.scale_factor();
                    own.paint_picture(bounds, window, cx);
                    window.set_cursor_style(cursor(&own.own.cursor), &hitbox);
                    if own.own.caret.is_some() {
                        let handler = ElementInputHandler::new(bounds, cx.entity());
                        window.handle_input(&own.own.focus.clone(), handler, cx);
                    }
                });
                listen(&area, bounds, &hitbox, window);
            },
        );
        let keys = div()
            .id("page")
            .track_focus(&self.own.focus)
            .absolute()
            .size_full()
            .on_key_down(cx.listener(|area, event: &KeyDownEvent, window, cx| {
                area.key(true, &event.keystroke, window, cx);
            }))
            .on_key_up(cx.listener(|area, event: &KeyUpEvent, window, cx| {
                area.key(false, &event.keystroke, window, cx);
            }));
        Some(keys.child(page.absolute().size_full()))
    }

    fn key(
        &mut self,
        is_down: bool,
        key: &gpui::Keystroke,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let Some(view) = &self.view else {
            return;
        };
        let modifiers = held(key.modifiers);
        match view.key(is_down, &key.key, key.key_char.as_deref(), modifiers) {
            Ok(false) if is_down => {
                let code = match key.key.as_str() {
                    "f6" => 0x75,
                    "f10" => 0x79,
                    _ => 0x12,
                };
                cx.emit(FromWeb::Key(fdash_web_view::Key {
                    code,
                    ctrl: modifiers.ctrl,
                    alt: modifiers.alt,
                    shift: modifiers.shift,
                }));
            }
            Ok(_) => {}
            Err(error) => self.log(&error, cx),
        }
        let _ = window;
    }

    /// The keyboard is with the page from now on.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.own.focus.focus(window, cx);
        if let Some(view) = self.view.as_ref().filter(|_| !self.has_focus) {
            let _ = view.focus(Leaving::Forwards);
        }
        self.has_focus = true;
        cx.notify();
    }

    fn pointed(&mut self, kind: PointerKind, at: Point<Pixels>, modifiers: gpui::Modifiers) {
        if let Some(view) = &self.view {
            let _ = view.pointer(Pointer {
                kind,
                x: f64::from(at.x),
                y: f64::from(at.y),
                is_held: self.own.is_held,
                modifiers: held(modifiers),
            });
        }
    }
}

fn listen(area: &Entity<WebArea>, bounds: Bounds<Pixels>, hitbox: &Hitbox, window: &mut Window) {
    let (own, over) = (area.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if !phase.bubble() || !over.is_hovered(window) {
            return;
        }
        own.update(cx, |area, cx| {
            area.enter(window, cx);
            area.own.is_held |= event.button == MouseButton::Left;
            let count = u32::try_from(event.click_count).unwrap_or(1);
            let kind = PointerKind::Down(button(event.button), count);
            area.pointed(kind, event.position - bounds.origin, event.modifiers);
            cx.stop_propagation();
        });
    });
    let own = area.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        own.update(cx, |area, _| {
            if phase.bubble() && (area.own.is_held || area.own.is_inside) {
                area.own.is_held &= event.button != MouseButton::Left;
                let kind = PointerKind::Up(button(event.button));
                area.pointed(kind, event.position - bounds.origin, event.modifiers);
            }
        });
    });
    let (own, over) = (area.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        let is_inside = over.is_hovered(window);
        own.update(cx, |area, _| {
            if !phase.bubble() {
                return;
            }
            // A selection goes on outside of the page while the button is held.
            if is_inside || area.own.is_held {
                area.pointed(
                    PointerKind::Move,
                    event.position - bounds.origin,
                    event.modifiers,
                );
            } else if area.own.is_inside {
                area.pointed(
                    PointerKind::Leave,
                    event.position - bounds.origin,
                    event.modifiers,
                );
            }
            area.own.is_inside = is_inside;
        });
    });
    let (own, over) = (area.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if !phase.bubble() || !over.should_handle_scroll(window) {
            return;
        }
        let by = match event.delta {
            ScrollDelta::Pixels(by) => by,
            ScrollDelta::Lines(by) => point(px(by.x * LINE), px(by.y * LINE)),
        };
        let at = event.position - bounds.origin;
        own.update(cx, |area, cx| {
            if let Some(view) = &area.view {
                let pair = |point: Point<Pixels>| (f64::from(point.x), f64::from(point.y));
                let _ = view.scroll(pair(by), pair(at), held(event.modifiers));
            }
            cx.stop_propagation();
        });
    });
}

fn held(modifiers: gpui::Modifiers) -> Modifiers {
    Modifiers {
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        meta: modifiers.platform,
    }
}

fn button(button: MouseButton) -> u32 {
    match button {
        MouseButton::Left => 1,
        MouseButton::Middle => 2,
        MouseButton::Right => 3,
        MouseButton::Navigate(_) => 0,
    }
}

fn cursor(name: &str) -> CursorStyle {
    match name {
        "pointer" => CursorStyle::PointingHand,
        "text" => CursorStyle::IBeam,
        "grab" => CursorStyle::OpenHand,
        "grabbing" => CursorStyle::ClosedHand,
        "ew-resize" | "col-resize" => CursorStyle::ResizeLeftRight,
        "ns-resize" | "row-resize" => CursorStyle::ResizeUpDown,
        "not-allowed" => CursorStyle::OperationNotAllowed,
        _ => CursorStyle::Arrow,
    }
}

/// Only what an input method commits comes here; keys go to the page as keys. What it composes is not shown yet.
impl EntityInputHandler for WebArea {
    fn text_for_range(
        &mut self,
        _: std::ops::Range<usize>,
        _: &mut Option<std::ops::Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<std::ops::Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<std::ops::Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.log("an input method made a text", cx);
        if let Some(view) = &self.view {
            let _ = view.text(text);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<std::ops::Range<usize>>,
        _: &str,
        _: Option<std::ops::Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }

    /// Where the list of an input method opens.
    fn bounds_for_range(
        &mut self,
        _: std::ops::Range<usize>,
        area: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let caret = self.own.caret?;
        #[expect(clippy::cast_precision_loss, reason = "a place on the screen")]
        let length = |n: i32| px(n as f32);
        Some(Bounds::new(
            area.origin + point(length(caret.x), length(caret.y)),
            size(length(caret.width.max(1)), length(caret.height)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
