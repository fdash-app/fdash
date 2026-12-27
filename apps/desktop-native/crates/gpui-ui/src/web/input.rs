//! Linux: a page has no window, so the app gives it the mouse, the wheel, the keys and what input methods make.

use std::ops::Range;

use fdash_app_model::PageAct;
use fdash_web_view::{Leaving, Modifiers, Place, Pointer, PointerKind, WebViewEvent};
use gpui::{
    Bounds, Context, CursorStyle, ElementInputHandler, Entity, EntityInputHandler, FocusHandle,
    Hitbox, HitboxBehavior, IntoElement, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, Styled as _, UTF16Selection, Window,
    canvas, point, px, size,
};

use super::pictures::Shot;
use super::{Browser, WebLayer};

/// A step of the wheel that comes as lines, in pixels.
const LINE: f32 = 40.0;

/// What the app does for a page by hand.
#[derive(Default)]
pub struct Hand {
    pub shot: Shot,
    cursor: String,
    /// The caret of the text field that has the focus in the page.
    caret: Option<Place>,
    is_held: bool,
    is_inside: bool,
}

/// Over the place of a page: its picture if the app draws it, and its input. `focus` is that of the window's root, which
/// gets all keys and hands them on with [`WebLayer::key`].
pub fn hand(layer: &Entity<WebLayer>, page: u64, focus: &FocusHandle) -> impl IntoElement + use<> {
    let (layer, focus) = (layer.clone(), focus.clone());
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            layer.update(cx, |own, cx| {
                own.paint_picture(page, bounds, window, cx);
                let Some(hand) = own.browsers.get(&page).map(|browser| &browser.hand) else {
                    return;
                };
                window.set_cursor_style(cursor(&hand.cursor), &hitbox);
                if own.keyboard == Some(page) && hand.caret.is_some() {
                    window.handle_input(&focus, ElementInputHandler::new(bounds, cx.entity()), cx);
                }
            });
            listen(&layer, page, bounds, &hitbox, window);
        },
    )
    .absolute()
    .size_full()
}

impl WebLayer {
    /// The keyboard is with the page from now on.
    pub(super) fn enter(&mut self, page: u64, cx: &mut Context<Self>) {
        if self.keyboard == Some(page) {
            return;
        }
        self.leave(cx);
        if let Some(browser) = self.browsers.get(&page) {
            // An engine that ended tells so itself.
            let _ = browser.view.focus(Leaving::Forwards);
            self.keyboard = Some(page);
            self.send(page, PageAct::FocusCame, cx);
        }
    }

    pub(super) fn leave(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.keyboard.take() else {
            return;
        };
        if let Some(browser) = self.browsers.get(&page) {
            // As above.
            let _ = browser.view.unfocus();
            self.send(page, PageAct::FocusWent, cx);
        }
    }

    /// Whether a page took the key.
    pub fn key(&mut self, is_down: bool, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.keyboard else {
            return false;
        };
        let Some(browser) = self.browsers.get(&page) else {
            self.keyboard = None;
            return false;
        };
        let modifiers = held(key.modifiers);
        match browser
            .view
            .key(is_down, &key.key, key.key_char.as_deref(), modifiers)
        {
            // Alt goes to neither, as on Windows.
            Ok(is_taken) => {
                if !is_taken && is_down && key.key != "alt" {
                    self.send(page, PageAct::FocusTaken, cx);
                }
            }
            Err(error) => self.fail(page, error, cx),
        }
        true
    }

    /// What the engine tells that a browser with a window of its own keeps to itself.
    pub(super) fn handed(&mut self, page: u64, event: WebViewEvent, cx: &mut Context<Self>) {
        let Some(browser) = self.browsers.get_mut(&page) else {
            return;
        };
        match event {
            WebViewEvent::Picture(picture) => return self.pictured(page, picture, cx),
            WebViewEvent::Cursor(name) => browser.hand.cursor = name,
            WebViewEvent::Typing(caret) => browser.hand.caret = caret,
            _ => return,
        }
        cx.notify();
    }

    fn pointed(
        &mut self,
        page: u64,
        kind: PointerKind,
        at: Point<Pixels>,
        modifiers: gpui::Modifiers,
    ) {
        if let Some(browser) = self.browsers.get(&page) {
            // An engine that ended tells so itself.
            let _ = browser.view.pointer(Pointer {
                kind,
                x: f64::from(at.x),
                y: f64::from(at.y),
                is_held: browser.hand.is_held,
                modifiers: held(modifiers),
            });
        }
    }

    fn pressed(
        &mut self,
        page: u64,
        event: &MouseDownEvent,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.enter(page, cx);
        if let Some(browser) = self.browsers.get_mut(&page) {
            browser.hand.is_held |= event.button == MouseButton::Left;
        }
        let count = u32::try_from(event.click_count).unwrap_or(1);
        let kind = PointerKind::Down(button(event.button), count);
        self.pointed(page, kind, at, event.modifiers);
    }

    fn released(&mut self, page: u64, event: &MouseUpEvent, at: Point<Pixels>) {
        let Some(hand) = self
            .hand_of(page)
            .filter(|hand| hand.is_held || hand.is_inside)
        else {
            return;
        };
        hand.is_held &= event.button != MouseButton::Left;
        self.pointed(
            page,
            PointerKind::Up(button(event.button)),
            at,
            event.modifiers,
        );
    }

    /// A selection goes on outside of the page while the button is held.
    fn moved_to(&mut self, page: u64, event: &MouseMoveEvent, at: Point<Pixels>, is_inside: bool) {
        let Some(hand) = self.hand_of(page) else {
            return;
        };
        let was_inside = std::mem::replace(&mut hand.is_inside, is_inside);
        if is_inside || hand.is_held {
            self.pointed(page, PointerKind::Move, at, event.modifiers);
        } else if was_inside {
            self.pointed(page, PointerKind::Leave, at, event.modifiers);
        }
    }

    fn hand_of(&mut self, page: u64) -> Option<&mut Hand> {
        self.browsers
            .get_mut(&page)
            .map(|browser| &mut browser.hand)
    }

    /// The page with the keyboard.
    fn typing(&self) -> Option<&Browser> {
        self.browsers.get(&self.keyboard?)
    }
}

fn listen(
    layer: &Entity<WebLayer>,
    page: u64,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    window: &mut Window,
) {
    let (own, over) = (layer.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && over.is_hovered(window) {
            let at = event.position - bounds.origin;
            own.update(cx, |layer, cx| layer.pressed(page, event, at, cx));
            cx.stop_propagation();
        }
    });
    let own = layer.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() {
            let at = event.position - bounds.origin;
            own.update(cx, |layer, _| layer.released(page, event, at));
        }
    });
    let (own, over) = (layer.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            let (at, is_inside) = (event.position - bounds.origin, over.is_hovered(window));
            own.update(cx, |layer, _| layer.moved_to(page, event, at, is_inside));
        }
    });
    let (own, over) = (layer.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if !phase.bubble() || !over.should_handle_scroll(window) {
            return;
        }
        let by = match event.delta {
            ScrollDelta::Pixels(by) => by,
            ScrollDelta::Lines(by) => point(px(by.x * LINE), px(by.y * LINE)),
        };
        let at = event.position - bounds.origin;
        let pair = |point: Point<Pixels>| (f64::from(point.x), f64::from(point.y));
        if let Some(browser) = own.read(cx).browsers.get(&page) {
            // An engine that ended tells so itself.
            let _ = browser
                .view
                .scroll(pair(by), pair(at), held(event.modifiers));
        }
        cx.stop_propagation();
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
impl EntityInputHandler for WebLayer {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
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

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        if let Some(browser) = self.typing() {
            // An engine that ended tells so itself.
            let _ = browser.view.text(text);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }

    /// Where the list of an input method opens.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        area: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let caret = self.typing()?.hand.caret?;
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
