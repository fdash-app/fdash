//! A field for one line of text: caret, selection, clipboard, and the input methods of the system through GPUI's
//! `EntityInputHandler`. Made after GPUI's own example `input.rs` (Apache-2.0).

mod element;
mod input_handler;

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Point, Render, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, actions, div,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::theme::Theme;
use element::TextElement;

actions!(
    text_field,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Paste,
        Cut,
        Copy
    ]
);

const CONTEXT: &str = "TextField";

/// The text is another one now.
pub struct TextFieldEvent(pub String);

pub struct TextField {
    focus: FocusHandle,
    label: SharedString,
    content: SharedString,
    /// In bytes, always at the bounds of characters.
    selected: Range<usize>,
    is_reversed: bool,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
    layout: Option<(ShapedLine, Bounds<Pixels>)>,
    is_selecting: bool,
    theme: Theme,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    pub fn bind_keys(cx: &mut App) {
        let context = Some(CONTEXT);
        cx.bind_keys([
            KeyBinding::new("backspace", Backspace, context),
            KeyBinding::new("delete", Delete, context),
            KeyBinding::new("left", Left, context),
            KeyBinding::new("right", Right, context),
            KeyBinding::new("shift-left", SelectLeft, context),
            KeyBinding::new("shift-right", SelectRight, context),
            KeyBinding::new("home", Home, context),
            KeyBinding::new("end", End, context),
            KeyBinding::new("shift-home", SelectHome, context),
            KeyBinding::new("shift-end", SelectEnd, context),
            KeyBinding::new("ctrl-a", SelectAll, context),
            KeyBinding::new("ctrl-v", Paste, context),
            KeyBinding::new("ctrl-c", Copy, context),
            KeyBinding::new("ctrl-x", Cut, context),
        ]);
    }

    /// `selected` is the part to type over, in bytes.
    pub fn new(
        label: String,
        text: String,
        selected: Range<usize>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus: cx.focus_handle(),
            label: label.into(),
            selected,
            content: text.into(),
            is_reversed: false,
            marked: None,
            layout: None,
            is_selecting: false,
            theme,
        }
    }

    /// Takes over the text of the model, which may be another one than was typed here.
    pub fn follow(
        &mut self,
        text: &str,
        selected: Range<usize>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) {
        if self.content != text {
            self.content = text.to_owned().into();
            self.selected = selected;
            self.is_reversed = false;
            self.marked = None;
        }
        self.theme = theme;
        cx.notify();
    }

    fn caret(&self) -> usize {
        if self.is_reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.is_reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let anchor = if self.is_reversed {
            self.selected.end
        } else {
            self.selected.start
        };
        self.is_reversed = offset < anchor;
        self.selected = offset.min(anchor)..offset.max(anchor);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn before(&self, offset: usize) -> usize {
        let mut starts = self.content.grapheme_indices(true).rev();
        starts
            .find_map(|(start, _)| (start < offset).then_some(start))
            .unwrap_or(0)
    }

    fn after(&self, offset: usize) -> usize {
        let mut starts = self.content.grapheme_indices(true);
        starts
            .find_map(|(start, _)| (start > offset).then_some(start))
            .unwrap_or(self.content.len())
    }

    fn selected_text(&self) -> &str {
        self.content.get(self.selected.clone()).unwrap_or_default()
    }

    /// Puts `text` where `range` is, or the selection, and tells about it.
    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selected.clone());
        let before = self.content.get(..range.start).unwrap_or_default();
        let after = self.content.get(range.end..).unwrap_or_default();
        self.content = format!("{before}{text}{after}").into();
        let end = range.start + text.len();
        self.selected = end..end;
        self.is_reversed = false;
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextFieldEvent(self.content.to_string()));
        cx.notify();
    }

    fn erase_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(offset, window, cx);
        }
        self.replace(None, "", window, cx);
    }

    fn copy_selected(&self, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.selected_text().to_owned()));
        }
    }

    fn offset_at(&self, position: Point<Pixels>) -> usize {
        let Some((line, bounds)) = &self.layout else {
            return 0;
        };
        line.closest_index_for_x(position.x - bounds.left())
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.is_selecting = true;
        let offset = self.offset_at(event.position);
        if event.click_count > 1 {
            self.move_to(0, window, cx);
            self.select_to(self.content.len(), window, cx);
        } else if event.modifiers.shift {
            self.select_to(offset, window, cx);
        } else {
            self.move_to(offset, window, cx);
        }
    }

    fn dragged(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.offset_at(event.position), window, cx);
        }
    }

    fn released(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Theme { colors, sizes } = self.theme;
        let is_focused = self.focus.is_focused(window);
        div()
            .id("text-field")
            .role(Role::TextInput)
            .aria_label(self.label.clone())
            .aria_value(self.content.clone())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|field, _: &Backspace, window, cx| {
                field.erase_to(field.before(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Delete, window, cx| {
                field.erase_to(field.after(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Left, window, cx| {
                let is_empty = field.selected.is_empty();
                let to = if is_empty {
                    field.before(field.caret())
                } else {
                    field.selected.start
                };
                field.move_to(to, window, cx);
            }))
            .on_action(cx.listener(|field, _: &Right, window, cx| {
                let is_empty = field.selected.is_empty();
                let to = if is_empty {
                    field.after(field.caret())
                } else {
                    field.selected.end
                };
                field.move_to(to, window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectLeft, window, cx| {
                field.select_to(field.before(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectRight, window, cx| {
                field.select_to(field.after(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Home, window, cx| field.move_to(0, window, cx)))
            .on_action(cx.listener(|field, _: &End, window, cx| {
                field.move_to(field.content.len(), window, cx);
            }))
            .on_action(
                cx.listener(|field, _: &SelectHome, window, cx| field.select_to(0, window, cx)),
            )
            .on_action(cx.listener(|field, _: &SelectEnd, window, cx| {
                field.select_to(field.content.len(), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectAll, window, cx| {
                field.move_to(0, window, cx);
                field.select_to(field.content.len(), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Paste, window, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    field.replace(None, &text.replace(['\r', '\n'], " "), window, cx);
                }
            }))
            .on_action(cx.listener(|field, _: &Copy, _, cx| field.copy_selected(cx)))
            .on_action(cx.listener(|field, _: &Cut, window, cx| {
                field.copy_selected(cx);
                field.replace(None, "", window, cx);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::released))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::released))
            .on_mouse_move(cx.listener(Self::dragged))
            .w_full()
            .h(sizes.control)
            .px_1p5()
            .flex()
            .items_center()
            .overflow_hidden()
            .bg(colors.surface)
            .text_color(colors.fg)
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(if is_focused {
                colors.focus_ring
            } else {
                colors.control_border
            })
            .child(TextElement::new(
                cx.entity(),
                colors.accent,
                colors.selected_bg,
            ))
    }
}
